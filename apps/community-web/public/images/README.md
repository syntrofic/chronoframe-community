# 登录页封面图

只替换这两个文件就可以换图，不必改页面代码。用 `object-fit: cover` 铺满对应容器，按容器比例出图，避免多余裁切。

| 用途                                    | 文件                           | 容器比例 | 建议像素 |
| --------------------------------------- | ------------------------------ | -------- | -------- |
| 桌面（两栏，图在右侧）                  | `gallery-cover-portrait.webp`  | 4:5      | 900×1125 |
| 手机（堆叠，图在上方，视口宽度 ≤623px） | `gallery-cover-landscape.webp` | 16:10    | 1000×625 |

当前文件是 2026-12-03 用未登录的 headless 浏览器拍摄的生产页 [https://gallery.syntrofic.com/demo/](https://gallery.syntrofic.com/demo/) 公开风景示例相册，按上面的比例裁切后导出。截图只包含公开照片墙，不含用户名、邮箱或登录态。相册内照片均为 Wikimedia Commons 的 CC0 风景照，来源见 `.impeccable/assets/pages-index-vue.md`。
