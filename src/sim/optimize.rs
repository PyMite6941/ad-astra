//! A small linear-programming solver (two-phase simplex), used by the
//! life-support planner (`planner.rs`).
//!
//! A linear programme is:
//!
//!   minimise    c₁x₁ + c₂x₂ + … + cₙxₙ
//!   subject to  each constraint  a₁x₁ + … + aₙxₙ  (≤, ≥ or =)  b
//!               every xⱼ ≥ 0
//!
//! HOW THE SIMPLEX METHOD WORKS (the short version):
//!   * The feasible region is a convex polytope; if there is an optimum, one of
//!     its corners is optimal. A "basis" is one corner.
//!   * Each constraint gets an extra variable so it becomes an equation:
//!       ≤  →  + slack     (slack ≥ 0 is the unused room)
//!       ≥  →  − surplus + artificial
//!       =  →  + artificial
//!   * Phase 1 minimises the sum of the artificial variables. If that can't reach
//!     0, no point satisfies every constraint: INFEASIBLE.
//!   * Phase 2 starts from that feasible corner and minimises the real objective.
//!     Each step ("pivot") moves along an edge to a neighbouring corner whose cost
//!     is lower. A variable whose "reduced cost" is negative would lower the
//!     cost if it grew; the ratio test finds how far it can grow before another
//!     variable hits 0. If nothing limits it: UNBOUNDED.
//!   * Bland's rule (always pick the lowest-numbered candidate) guarantees the
//!     method never cycles, at the price of sometimes taking more steps — fine for
//!     the dozen-variable problems a base produces.
//!
//! Reference: Chvátal, *Linear Programming* (1983), chapters 2–3.

/// Which way a constraint points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmp {
    Le,
    Ge,
    Eq,
}

/// One row: `coeffs · x  cmp  rhs`.
#[derive(Clone, Debug)]
pub struct Constraint {
    pub coeffs: Vec<f64>,
    pub cmp: Cmp,
    pub rhs: f64,
}

impl Constraint {
    pub fn new(coeffs: Vec<f64>, cmp: Cmp, rhs: f64) -> Constraint {
        Constraint { coeffs, cmp, rhs }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum LpResult {
    Optimal { x: Vec<f64>, objective: f64 },
    Infeasible,
    Unbounded,
}

const EPS: f64 = 1e-9;

/// Minimise `c · x` subject to `cons` and `x ≥ 0`.
pub fn minimize(c: &[f64], cons: &[Constraint]) -> LpResult {
    let n = c.len();
    let m = cons.len();
    // Normalise so every right-hand side is ≥ 0 (multiply the row by −1 if not).
    let rows: Vec<(Vec<f64>, Cmp, f64)> = cons
        .iter()
        .map(|k| {
            assert_eq!(k.coeffs.len(), n, "every constraint needs one coefficient per variable");
            if k.rhs < 0.0 {
                let flip = match k.cmp {
                    Cmp::Le => Cmp::Ge,
                    Cmp::Ge => Cmp::Le,
                    Cmp::Eq => Cmp::Eq,
                };
                (k.coeffs.iter().map(|v| -v).collect(), flip, -k.rhs)
            } else {
                (k.coeffs.clone(), k.cmp, k.rhs)
            }
        })
        .collect();

    // Column layout: [ x (n) | slack/surplus (one per ≤ or ≥ row) | artificial (one per ≥ or = row) | rhs ]
    let n_slack = rows.iter().filter(|r| r.1 != Cmp::Eq).count();
    let n_art = rows.iter().filter(|r| r.1 != Cmp::Le).count();
    let cols = n + n_slack + n_art;
    let first_art = n + n_slack;
    let mut t = vec![vec![0.0; cols + 1]; m];
    let mut basis = vec![0usize; m];
    let (mut s, mut a) = (n, first_art);
    for (i, (coeffs, cmp, rhs)) in rows.iter().enumerate() {
        t[i][..n].copy_from_slice(coeffs);
        t[i][cols] = *rhs;
        match cmp {
            Cmp::Le => {
                t[i][s] = 1.0;
                basis[i] = s; // the slack starts in the basis
                s += 1;
            }
            Cmp::Ge => {
                t[i][s] = -1.0;
                s += 1;
                t[i][a] = 1.0;
                basis[i] = a;
                a += 1;
            }
            Cmp::Eq => {
                t[i][a] = 1.0;
                basis[i] = a;
                a += 1;
            }
        }
    }

    // Phase 1: minimise the sum of artificials.
    if n_art > 0 {
        let cost1: Vec<f64> = (0..cols).map(|j| if j >= first_art { 1.0 } else { 0.0 }).collect();
        run(&mut t, &mut basis, &cost1, &|_| true);
        let infeas: f64 = (0..m).filter(|&i| basis[i] >= first_art).map(|i| t[i][cols]).sum();
        if infeas > 1e-7 {
            return LpResult::Infeasible;
        }
        // Push any artificial still in the basis (at value 0) out, if a real column can replace it.
        for i in 0..m {
            if basis[i] >= first_art {
                if let Some(j) = (0..first_art).find(|&j| t[i][j].abs() > EPS) {
                    pivot(&mut t, i, j);
                    basis[i] = j;
                }
                // Otherwise the row is redundant; its artificial stays at 0 forever.
            }
        }
    }

    // Phase 2: the real objective; artificials may not re-enter.
    let cost2: Vec<f64> = (0..cols).map(|j| if j < n { c[j] } else { 0.0 }).collect();
    if !run(&mut t, &mut basis, &cost2, &|j| j < first_art) {
        return LpResult::Unbounded;
    }
    let mut x = vec![0.0; n];
    for i in 0..m {
        if basis[i] < n {
            x[basis[i]] = t[i][cols].max(0.0);
        }
    }
    let objective = x.iter().zip(c).map(|(xi, ci)| xi * ci).sum();
    LpResult::Optimal { x, objective }
}

/// Simplex iterations until no column improves the cost. Returns false if unbounded.
fn run(t: &mut [Vec<f64>], basis: &mut [usize], cost: &[f64], may_enter: &dyn Fn(usize) -> bool) -> bool {
    let m = t.len();
    let rhs = t[0].len() - 1;
    // Each pivot visits a new corner; a generous cap guards against float trouble.
    for _ in 0..10_000 {
        // Entering column: first one (Bland) with a negative reduced cost
        //   r_j = c_j − Σᵢ c_basis(i) · t[i][j]
        let enter = (0..rhs).find(|&j| {
            may_enter(j) && !basis.contains(&j) && cost[j] - (0..m).map(|i| cost[basis[i]] * t[i][j]).sum::<f64>() < -EPS
        });
        let Some(e) = enter else { return true };
        // Leaving row: smallest ratio rhs / t[i][e] over rows where t[i][e] > 0;
        // ties go to the lowest-numbered basic variable (Bland).
        let mut leave: Option<usize> = None;
        let mut best = f64::INFINITY;
        for i in 0..m {
            if t[i][e] > EPS {
                let ratio = t[i][rhs] / t[i][e];
                let better = ratio < best - EPS || (ratio < best + EPS && leave.is_some_and(|l| basis[i] < basis[l]));
                if leave.is_none() || better {
                    best = ratio;
                    leave = Some(i);
                }
            }
        }
        let Some(l) = leave else { return false };
        pivot(t, l, e);
        basis[l] = e;
    }
    true
}

/// Make column `col` a unit vector with its 1 in row `row` (Gauss–Jordan step).
fn pivot(t: &mut [Vec<f64>], row: usize, col: usize) {
    let p = t[row][col];
    for v in t[row].iter_mut() {
        *v /= p;
    }
    let pivot_row = t[row].clone();
    for (i, r) in t.iter_mut().enumerate() {
        if i != row {
            let f = r[col];
            if f != 0.0 {
                for (v, pv) in r.iter_mut().zip(&pivot_row) {
                    *v -= f * pv;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn optimal(r: LpResult) -> (Vec<f64>, f64) {
        match r {
            LpResult::Optimal { x, objective } => (x, objective),
            other => panic!("expected optimal, got {other:?}"),
        }
    }

    #[test]
    fn textbook_maximisation() {
        // max x + y  s.t. x + 2y ≤ 4, 3x + y ≤ 6  →  corner (1.6, 1.2), value 2.8
        let (x, obj) = optimal(minimize(&[-1.0, -1.0], &[
            Constraint::new(vec![1.0, 2.0], Cmp::Le, 4.0),
            Constraint::new(vec![3.0, 1.0], Cmp::Le, 6.0),
        ]));
        assert!((x[0] - 1.6).abs() < 1e-9 && (x[1] - 1.2).abs() < 1e-9, "{x:?}");
        assert!((obj + 2.8).abs() < 1e-9);
    }

    #[test]
    fn covering_problem_needs_phase_one() {
        // min 2x + 3y  s.t. x + y ≥ 4, x + 3y ≥ 6  →  corners (6,0)=12, (3,1)=9, (0,4)=12
        let (x, obj) = optimal(minimize(&[2.0, 3.0], &[
            Constraint::new(vec![1.0, 1.0], Cmp::Ge, 4.0),
            Constraint::new(vec![1.0, 3.0], Cmp::Ge, 6.0),
        ]));
        assert!((obj - 9.0).abs() < 1e-9 && (x[0] - 3.0).abs() < 1e-9, "{x:?}");
    }

    #[test]
    fn equality_and_negative_rhs() {
        // min x  s.t. x + y = 5, −y ≥ −3 (i.e. y ≤ 3)  →  x = 2
        let (x, _) = optimal(minimize(&[1.0, 0.0], &[
            Constraint::new(vec![1.0, 1.0], Cmp::Eq, 5.0),
            Constraint::new(vec![0.0, -1.0], Cmp::Ge, -3.0),
        ]));
        assert!((x[0] - 2.0).abs() < 1e-9 && (x[1] - 3.0).abs() < 1e-9, "{x:?}");
    }

    #[test]
    fn reports_infeasible_and_unbounded() {
        let infeasible = minimize(&[1.0], &[Constraint::new(vec![1.0], Cmp::Ge, 2.0), Constraint::new(vec![1.0], Cmp::Le, 1.0)]);
        assert_eq!(infeasible, LpResult::Infeasible);
        let unbounded = minimize(&[-1.0, 0.0], &[Constraint::new(vec![1.0, -1.0], Cmp::Le, 1.0)]);
        assert_eq!(unbounded, LpResult::Unbounded);
    }

    #[test]
    fn degenerate_problem_terminates() {
        // Several constraints meet at one corner (classic cycling trap for naive rules).
        let (_, obj) = optimal(minimize(&[-0.75, 150.0, -0.02, 6.0], &[
            Constraint::new(vec![0.25, -60.0, -0.04, 9.0], Cmp::Le, 0.0),
            Constraint::new(vec![0.5, -90.0, -0.02, 3.0], Cmp::Le, 0.0),
            Constraint::new(vec![0.0, 0.0, 1.0, 0.0], Cmp::Le, 1.0),
        ]));
        // Beale's example: optimum −0.05.
        assert!((obj + 0.05).abs() < 1e-9, "{obj}");
    }
}
