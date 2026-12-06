# MyAPIGW Desktop（Tauri）

托盘常驻的桌面端：拦截告警、一键打开控制台。

**独立 workspace**：`src-tauri` 不并入仓库根部的 Cargo workspace（Tauri 构建链
与前端产物耦合，独立构建）。

## 开发

```bash
# 终端 1：前端 dev server（tauri.conf.json 的 devUrl 指向 1420）
npm --prefix ../webapp install && npm --prefix ../webapp run dev

# 终端 2：桌面端
npm install
npm run dev
```

## 构建

```bash
npm --prefix ../webapp run build   # 先产出 webapp/dist（frontendDist）
npm run build                       # tauri build
```
