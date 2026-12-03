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
- 事实列表使用放大的 Heroicons outline 图标（礼物、信号、地球，见 `lib/landing-icons.ts`），经 `Icon` 渲染，视觉尺寸 2.5rem。
- 图标必须是有状态组件：`Icon` 要把 `data-size` 等属性透传给 SVG，函数式组件（例如 `@heroicons/vue`）只会透传 class/style，图标会撑满容器。

## 图像

- 封面是未登录拍摄的生产页 `https://gallery.syntrofic.com/demo/` 公开相册截图，按容器比例裁切，画面不含用户名、邮箱或登录态。换图只需覆盖 `public/images/gallery-cover-portrait.webp`（900×1125，4:5）和 `gallery-cover-landscape.webp`（1000×625，16:10），说明见 `public/images/README.md`。照片与截图来源见 `.impeccable/assets/pages-index-vue.md`。
- 图片容器只由 CSS 定义尺寸：桌面 `aspect-ratio: 4/5`，堆叠后 `16/10`；`<img>` 用 `position: absolute` 等价的 `width/height: 100%` 加 `object-fit: cover`，在任何视口宽高下铺满、不留白边、不变形。
- 桌面和手机各一张图（`gallery-cover-portrait.webp` 900×1125、`gallery-cover-landscape.webp` 1000×625），用 `<picture>` 按 623px 断点切换，各自按显示比例裁切。
- 图片只用于展示公开画廊的样子，不能包装成用户评价、背书或统计数据。

## 动效

- 页面不使用滚动驱动叙事、漂浮证据卡、复杂粒子、闪烁或会遮挡内容的动效。

## 可访问性

- 所有区块有命名标题；主要图片有描述性替代文本，纯装饰图片使用空 `alt`。
- 主行动在桌面和移动第一屏完整可见，并可通过键盘焦点到达。
- 登录失败和登录不可用状态使用 `Banner` 反馈。
- 链接和按钮保留清晰可见的 focus outline。
