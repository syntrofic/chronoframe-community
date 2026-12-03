// `/` 的 Astryx 样式（reset.css 等）是全局的，只能随这一页整页加载，
// 不能被站内导航带进相册和后台。进入 `/` 时若是站内跳转，就改成整页跳转。
export default defineNuxtRouteMiddleware((to, from) => {
  if (import.meta.client && to.path === '/' && from.path !== to.path) {
    return navigateTo(to.fullPath, { external: true })
  }
})
