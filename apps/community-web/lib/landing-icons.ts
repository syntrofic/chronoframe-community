// ArrowRightIcon / PhotoIcon / SparklesIcon 取自 Heroicons v2.2.0 outline（MIT，Copyright (c) Tailwind Labs, Inc.）。
// 必须是有状态组件：@syntrofic/core 的 Icon 要把 data-size / data-color 等属性透传给它，
// 函数式组件只会透传 class / style，尺寸会丢，图标撑满容器。
import { defineComponent, h } from 'vue'

function glyph(name: string, d: string) {
  return defineComponent({
    name,
    setup: () => () =>
      h(
        'svg',
        {
          fill: 'none',
          viewBox: '0 0 24 24',
          'stroke-width': '1.5',
          stroke: 'currentColor',
          'aria-hidden': 'true',
          'data-slot': 'icon',
        },
        [
          h('path', {
            'stroke-linecap': 'round',
            'stroke-linejoin': 'round',
            d,
          }),
        ],
      ),
  })
}

export const ArrowRightIcon = glyph(
  'ArrowRightIcon',
  'M13.5 4.5 21 12m0 0-7.5 7.5M21 12H3',
)

export const PhotoIcon = glyph(
  'PhotoIcon',
  'm2.25 15.75 5.159-5.159a2.25 2.25 0 0 1 3.182 0l5.159 5.159m-1.5-1.5 1.409-1.409a2.25 2.25 0 0 1 3.182 0l2.909 2.909m-18 3.75h16.5a1.5 1.5 0 0 0 1.5-1.5V6a1.5 1.5 0 0 0-1.5-1.5H3.75A1.5 1.5 0 0 0 2.25 6v12a1.5 1.5 0 0 0 1.5 1.5Zm10.5-11.25h.008v.008h-.008V8.25Zm.375 0a.375.375 0 1 1-.75 0 .375.375 0 0 1 .75 0Z',
)

export const SparklesIcon = glyph(
  'SparklesIcon',
  'M9.813 15.904 9 18.75l-.813-2.846a4.5 4.5 0 0 0-3.09-3.09L2.25 12l2.846-.813a4.5 4.5 0 0 0 3.09-3.09L9 5.25l.813 2.846a4.5 4.5 0 0 0 3.09 3.09L15.75 12l-2.846.813a4.5 4.5 0 0 0-3.09 3.09ZM18.259 8.715 18 9.75l-.259-1.035a3.375 3.375 0 0 0-2.455-2.456L14.25 6l1.036-.259a3.375 3.375 0 0 0 2.455-2.456L18 2.25l.259 1.035a3.375 3.375 0 0 0 2.456 2.456L21.75 6l-1.035.259a3.375 3.375 0 0 0-2.456 2.456ZM16.894 20.567 16.5 21.75l-.394-1.183a2.25 2.25 0 0 0-1.423-1.423L13.5 18.75l1.183-.394a2.25 2.25 0 0 0 1.423-1.423l.394-1.183.394 1.183a2.25 2.25 0 0 0 1.423 1.423l1.183.394-1.183.394a2.25 2.25 0 0 0-1.423 1.423Z',
)

// 服务特点图标与商标：自绘的扁平图标（Astryx 的图标体系只提供 chevron、check、calendar 等界面语义图标，
// 没有礼物、地图定位、地球这类内容图标，所以自己画）。语言统一：
// - 24×24 栅格，纯色，无渐变、无阴影；
// - .ic-solid 实心主体（currentColor），.ic-cut / .ic-cut-fill 镂空细节（用底色画出），
//   .ic-line 与镂空线同宽（1.7）的描边线条，端点和转角一律圆角；
// - 镂空色来自 --ic-cut，由所在底板设置，这样同一份几何可以放在浅底板或深色商标块上。
function flatIcon(name: string, shapes: () => ReturnType<typeof h>[]) {
  return defineComponent({
    name,
    setup: () => () =>
      h(
        'svg',
        {
          viewBox: '0 0 24 24',
          'aria-hidden': 'true',
          class: 'ic',
          focusable: 'false',
        },
        shapes(),
      ),
  })
}

const solid = (tag: string, attrs: Record<string, string | number>) =>
  h(tag, { ...attrs, class: 'ic-solid' })
const cut = (d: string) => h('path', { d, class: 'ic-cut' })
const cutFill = (tag: string, attrs: Record<string, string | number>) =>
  h(tag, { ...attrs, class: 'ic-cut-fill' })
const line = (d: string) => h('path', { d, class: 'ic-line' })

export const FactFreeIcon = flatIcon('FactFreeIcon', () => [
  solid('rect', { x: 3, y: 8, width: 18, height: 4, rx: 1.5 }),
  solid('rect', { x: 4.5, y: 13, width: 15, height: 8, rx: 1.5 }),
  cut('M12 8v13'),
  line('M12 7.5C10.9 4.3 7 4.3 7.3 6.6c.2 1.1 2.3.9 4.7.9'),
  line('M12 7.5c1.1-3.2 5-3.2 4.7-.9-.2 1.1-2.3.9-4.7.9'),
])

export const FactMainlandIcon = flatIcon('FactMainlandIcon', () => [
  solid('path', {
    d: 'M12 21.5s-4.8-4.3-4.8-8.2a4.8 4.8 0 0 1 9.6 0c0 3.9-4.8 8.2-4.8 8.2z',
  }),
  cutFill('circle', { cx: 12, cy: 13.2, r: 1.9 }),
  line('M7.9 7.6a6 6 0 0 1 8.2 0'),
  line('M5.1 4.9a9.8 9.8 0 0 1 13.8 0'),
])

export const FactGlobalIcon = flatIcon('FactGlobalIcon', () => [
  solid('circle', { cx: 12, cy: 12, r: 9.5 }),
  cut(
    'M12 2.5c2.6 2.6 4 5.8 4 9.5s-1.4 6.9-4 9.5c-2.6-2.6-4-5.8-4-9.5s1.4-6.9 4-9.5z',
  ),
  cut('M2.5 12h19'),
  cut('M4.4 7.5h15.2'),
  cut('M4.4 16.5h15.2'),
])

// ChronoFrame 商标：实心相框，镂出山形与太阳。放在深色块上使用。
export const BrandMarkIcon = flatIcon('BrandMarkIcon', () => [
  solid('rect', { x: 3, y: 4.5, width: 18, height: 15, rx: 3.5 }),
  cutFill('path', { d: 'M2 20v-3.6l5.6-5.4 3.7 3.7 2.9-2.7L22 18.2V20z' }),
  cutFill('circle', { cx: 16.2, cy: 9, r: 1.9 }),
])
