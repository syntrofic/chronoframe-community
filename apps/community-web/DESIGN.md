# ChronoFrame 公益相册设计系统

本文件记录社区登录/介绍页 `/` 的设计约束。该页是 Nuxt 页面 `pages/index.vue`，按 Astryx 官方 `login-split` 模板搭建，使用 Vue 3 移植版组件库 `@syntrofic/core` 和 Neutral 主题（主题 CSS 与字体已固化在 `assets/astryx/`）。它不是全站后台设计规范；后台与画廊内部页面仍沿用既有 ChronoFrame 界面语言。

Astryx 的 `reset.css` 等样式是全局的，只随本页加载。`middleware/landing-hard-nav.global.ts` 把站内跳转进入 `/` 改成整页跳转，避免这些样式留在相册和后台里；页面内的链接都是普通 `<a>`，离开时本来就是整页跳转。

## 设计意图

首页面向普通摄影用户。页面是 `login-split` 双栏卡片：左栏标题是「尽情展示您的作品！」（所有视口只占一行），副标题说明免费服务与自动审核，三条事实是「免费」「大陆网络优化」「国际网络优化」。右栏是封面图，来自生产站公开示例页 `https://gallery.syntrofic.com/demo/` 的真机截图。以后换图只需覆盖 `public/images/` 里的两个文件。

## 色彩与字体

完全由 Astryx Neutral 主题的令牌决定（`--color-*`、`--spacing-*`、`--radius-*`），页面不写十六进制颜色和固定像素。字体由主题的 Figtree 加系统中文字体兜底。

## 布局

- 卡片最大宽度 1000px，居中；`Grid` 使用 `repeat: fit`、列最小宽度 240px，两栏在卡片宽度 575px 以下堆叠，图片排到表单上方。
- 页面不写自定义宽高比之外的布局；间距、对齐全部用 `Center`、`VStack`、`HStack`、`Grid`、`Card` 的 props。
- 页脚给出服务方、联系邮箱和 AGPL 源码链接。

## 组件语言

- 主行动是 `Button variant="primary" size="lg"`，登录不可用时禁用并显示 `Banner`。
- 三个服务特点图标（免费、大陆网络优化、国际网络优化）和 ChronoFrame 商标是自绘的扁平图标，见 `lib/landing-icons.ts`。Astryx 的图标体系只有 chevron、check、calendar 这类界面语义图标，没有礼物、定位、地球，所以自绘。语言统一：24 栅格，纯色，无渐变、无阴影；`ic-solid` 实心主体，`ic-cut` / `ic-cut-fill` 用底色镂出细节，`ic-line` 是同宽（1.7）的圆角线条。底板是纯色圆角方块，没有描边和阴影。镂空色由底板的 `--ic-cut` 提供。
- 图标必须是有状态组件：`Icon` 要把 `data-size` 等属性透传给 SVG，函数式组件（例如 `@heroicons/vue`）只会透传 class/style，图标会撑满容器。

## 图像

- 配图是两张真实截图：桌面整屏截图（含浏览器框与任务栏日期，`public/images/gallery-shot-desktop.webp`，1600×1000）和手机截图（通用外框合成，`gallery-shot-phone.webp`，836×1728，透明背景）。内容都是未登录状态下的 `https://gallery.syntrofic.com/demo/`，联系邮箱已模糊。换图只需覆盖这两个文件，说明见 `public/images/README.md`。照片与截图来源见 `.impeccable/assets/pages-index-vue.md`。
- 右侧舞台里两张图叠放：桌面图在左上，手机图压在右下角，都按自然比例显示，不使用 `object-fit: cover`，不裁切不拉伸；舞台只负责背景和留白。窄屏下手机图占比加大，仍保持叠放。
- 版式是左文右图的单卡片（已确定，不再提供 `?layout=` 切换）。标题 9 个字符固定一行：容器查询单位 `cqi` 按容器宽度取字号，不支持时退回 `vw`。
- 图片只用于展示公开画廊的样子，不能包装成用户评价、背书或统计数据。

## 动效

- 页面不使用滚动驱动叙事、漂浮证据卡、复杂粒子、闪烁或会遮挡内容的动效。

## 可访问性

- 所有区块有命名标题；主要图片有描述性替代文本，纯装饰图片使用空 `alt`。
- 主行动在桌面和移动第一屏完整可见，并可通过键盘焦点到达。
- 登录失败和登录不可用状态使用 `Banner` 反馈。
- 链接和按钮保留清晰可见的 focus outline。
