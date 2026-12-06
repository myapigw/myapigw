import { defineConfig } from "vitepress";

export default defineConfig({
  title: "MyAPIGW",
  description: "本地优先的 AI 与 GitHub API 安全审计与策略网关",
  themeConfig: {
    nav: [
      { text: "指南", link: "/guide/getting-started" },
      { text: "隐私承诺", link: "/privacy" },
      { text: "GitHub", link: "https://github.com/myapigw/myapigw" },
    ],
    sidebar: [
      {
        text: "指南",
        items: [
          { text: "快速开始", link: "/guide/getting-started" },
          { text: "架构", link: "/guide/architecture" },
          { text: "Lua 策略", link: "/guide/policy" },
          { text: "审计 Schema", link: "/guide/audit-schema" },
          { text: "自托管", link: "/guide/self-hosting" },
        ],
      },
      {
        text: "承诺",
        items: [{ text: "隐私承诺", link: "/privacy" }],
      },
    ],
    socialLinks: [{ icon: "github", link: "https://github.com/myapigw/myapigw" }],
  },
});
