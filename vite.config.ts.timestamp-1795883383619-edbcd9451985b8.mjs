// vite.config.ts
import { defineConfig } from "file:///C:/Users/solo/Desktop/music-client/melody/node_modules/vite/dist/node/index.js";
import { svelte } from "file:///C:/Users/solo/Desktop/music-client/melody/node_modules/@sveltejs/vite-plugin-svelte/src/index.js";
import path from "path";
import { fileURLToPath } from "url";
var __vite_injected_original_import_meta_url = "file:///C:/Users/solo/Desktop/music-client/melody/vite.config.ts";
var __dirname = path.dirname(fileURLToPath(__vite_injected_original_import_meta_url));
var vite_config_default = defineConfig({
  plugins: [svelte()],
  resolve: {
    alias: {
      "$lib": path.resolve(__dirname, "src/lib"),
      "$components": path.resolve(__dirname, "src/lib/components"),
      "$stores": path.resolve(__dirname, "src/lib/stores"),
      "$utils": path.resolve(__dirname, "src/lib/utils")
    }
  },
  build: {
    target: "es2022",
    minify: "esbuild",
    sourcemap: true
  },
  server: {
    port: 1420,
    strictPort: true,
    hmr: {
      port: 1421
    }
  },
  clearScreen: false
});
export {
  vite_config_default as default
};
//# sourceMappingURL=data:application/json;base64,ewogICJ2ZXJzaW9uIjogMywKICAic291cmNlcyI6IFsidml0ZS5jb25maWcudHMiXSwKICAic291cmNlc0NvbnRlbnQiOiBbImNvbnN0IF9fdml0ZV9pbmplY3RlZF9vcmlnaW5hbF9kaXJuYW1lID0gXCJDOlxcXFxVc2Vyc1xcXFxzb2xvXFxcXERlc2t0b3BcXFxcbXVzaWMtY2xpZW50XFxcXG1lbG9keVwiO2NvbnN0IF9fdml0ZV9pbmplY3RlZF9vcmlnaW5hbF9maWxlbmFtZSA9IFwiQzpcXFxcVXNlcnNcXFxcc29sb1xcXFxEZXNrdG9wXFxcXG11c2ljLWNsaWVudFxcXFxtZWxvZHlcXFxcdml0ZS5jb25maWcudHNcIjtjb25zdCBfX3ZpdGVfaW5qZWN0ZWRfb3JpZ2luYWxfaW1wb3J0X21ldGFfdXJsID0gXCJmaWxlOi8vL0M6L1VzZXJzL3NvbG8vRGVza3RvcC9tdXNpYy1jbGllbnQvbWVsb2R5L3ZpdGUuY29uZmlnLnRzXCI7aW1wb3J0IHsgZGVmaW5lQ29uZmlnIH0gZnJvbSAndml0ZSc7XG5pbXBvcnQgeyBzdmVsdGUgfSBmcm9tICdAc3ZlbHRlanMvdml0ZS1wbHVnaW4tc3ZlbHRlJztcbmltcG9ydCBwYXRoIGZyb20gJ3BhdGgnO1xuaW1wb3J0IHsgZmlsZVVSTFRvUGF0aCB9IGZyb20gJ3VybCc7XG5cbmNvbnN0IF9fZGlybmFtZSA9IHBhdGguZGlybmFtZShmaWxlVVJMVG9QYXRoKGltcG9ydC5tZXRhLnVybCkpO1xuXG5leHBvcnQgZGVmYXVsdCBkZWZpbmVDb25maWcoe1xuICBwbHVnaW5zOiBbc3ZlbHRlKCldLFxuICByZXNvbHZlOiB7XG4gICAgYWxpYXM6IHtcbiAgICAgICckbGliJzogcGF0aC5yZXNvbHZlKF9fZGlybmFtZSwgJ3NyYy9saWInKSxcbiAgICAgICckY29tcG9uZW50cyc6IHBhdGgucmVzb2x2ZShfX2Rpcm5hbWUsICdzcmMvbGliL2NvbXBvbmVudHMnKSxcbiAgICAgICckc3RvcmVzJzogcGF0aC5yZXNvbHZlKF9fZGlybmFtZSwgJ3NyYy9saWIvc3RvcmVzJyksXG4gICAgICAnJHV0aWxzJzogcGF0aC5yZXNvbHZlKF9fZGlybmFtZSwgJ3NyYy9saWIvdXRpbHMnKSxcbiAgICB9LFxuICB9LFxuICBidWlsZDoge1xuICAgIHRhcmdldDogJ2VzMjAyMicsXG4gICAgbWluaWZ5OiAnZXNidWlsZCcsXG4gICAgc291cmNlbWFwOiB0cnVlLFxuICB9LFxuICBzZXJ2ZXI6IHtcbiAgICBwb3J0OiAxNDIwLFxuICAgIHN0cmljdFBvcnQ6IHRydWUsXG4gICAgaG1yOiB7XG4gICAgICBwb3J0OiAxNDIxLFxuICAgIH0sXG4gIH0sXG4gIGNsZWFyU2NyZWVuOiBmYWxzZSxcbn0pOyJdLAogICJtYXBwaW5ncyI6ICI7QUFBeVQsU0FBUyxvQkFBb0I7QUFDdFYsU0FBUyxjQUFjO0FBQ3ZCLE9BQU8sVUFBVTtBQUNqQixTQUFTLHFCQUFxQjtBQUh1SyxJQUFNLDJDQUEyQztBQUt0UCxJQUFNLFlBQVksS0FBSyxRQUFRLGNBQWMsd0NBQWUsQ0FBQztBQUU3RCxJQUFPLHNCQUFRLGFBQWE7QUFBQSxFQUMxQixTQUFTLENBQUMsT0FBTyxDQUFDO0FBQUEsRUFDbEIsU0FBUztBQUFBLElBQ1AsT0FBTztBQUFBLE1BQ0wsUUFBUSxLQUFLLFFBQVEsV0FBVyxTQUFTO0FBQUEsTUFDekMsZUFBZSxLQUFLLFFBQVEsV0FBVyxvQkFBb0I7QUFBQSxNQUMzRCxXQUFXLEtBQUssUUFBUSxXQUFXLGdCQUFnQjtBQUFBLE1BQ25ELFVBQVUsS0FBSyxRQUFRLFdBQVcsZUFBZTtBQUFBLElBQ25EO0FBQUEsRUFDRjtBQUFBLEVBQ0EsT0FBTztBQUFBLElBQ0wsUUFBUTtBQUFBLElBQ1IsUUFBUTtBQUFBLElBQ1IsV0FBVztBQUFBLEVBQ2I7QUFBQSxFQUNBLFFBQVE7QUFBQSxJQUNOLE1BQU07QUFBQSxJQUNOLFlBQVk7QUFBQSxJQUNaLEtBQUs7QUFBQSxNQUNILE1BQU07QUFBQSxJQUNSO0FBQUEsRUFDRjtBQUFBLEVBQ0EsYUFBYTtBQUNmLENBQUM7IiwKICAibmFtZXMiOiBbXQp9Cg==
