import { defineConfig } from "vite";

export default defineConfig({
  build: { target: "es2022" },
  server: {
    // Same security headers as on Vercel (public/vercel.json), so problems show up locally.
    headers: {
      "Cross-Origin-Opener-Policy": "same-origin",
      "X-Content-Type-Options": "nosniff",
    },
  },
});
