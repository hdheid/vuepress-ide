import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./App.vue";

// 创建 Vue 应用实例
const app = createApp(App);

// 创建并使用 Pinia 状态管理
const pinia = createPinia();
app.use(pinia);

// 挂载应用到 DOM
app.mount("#app");
