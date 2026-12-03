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

// 三个服务特点图标：自绘，24×24 网格，圆角端点，描边宽度由 --ic-stroke 控制。
// .ic-shape 是主形体（可由 --ic-fill 上色实现双色），.ic-detail 是细节线（可由 --ic-detail 换色）。
// 三套整页方案只通过 CSS 变量换风格，几何完全一致。
function factIcon(name: string, shapes: () => ReturnType<typeof h>[]) {
  return defineComponent({
    name,
    setup: () => () =>
      h(
        'svg',
        {
          viewBox: '0 0 24 24',
          'stroke-linecap': 'round',
          'stroke-linejoin': 'round',
          'aria-hidden': 'true',
          class: 'ic',
          focusable: 'false',
        },
        shapes(),
      ),
  })
}

const shape = (tag: string, attrs: Record<string, string | number>) =>
  h(tag, { ...attrs, class: 'ic-shape' })
const detail = (d: string) => h('path', { d, class: 'ic-detail' })

export const FactFreeIcon = factIcon('FactFreeIcon', () => [
  shape('rect', { x: 4, y: 10.5, width: 16, height: 10.5, rx: 2 }),
  shape('rect', { x: 3, y: 7, width: 18, height: 3.5, rx: 1.25 }),
  detail('M12 7v14'),
  detail('M12 7c-1.3-3.4-5.4-3.2-5.2-.8.1 1.4 2.6.8 5.2.8'),
  detail('M12 7c1.3-3.4 5.4-3.2 5.2-.8-.1 1.4-2.6.8-5.2.8'),
])

export const FactMainlandIcon = factIcon('FactMainlandIcon', () => [
  shape('path', {
    d: 'M12 21.5s-4.8-4.3-4.8-8.2a4.8 4.8 0 0 1 9.6 0c0 3.9-4.8 8.2-4.8 8.2z',
  }),
  detail('M12 11.6a1.7 1.7 0 1 0 0 3.4 1.7 1.7 0 0 0 0-3.4z'),
  detail('M7.9 7.6a6 6 0 0 1 8.2 0'),
  detail('M5.1 4.9a9.8 9.8 0 0 1 13.8 0'),
])

export const FactGlobalIcon = factIcon('FactGlobalIcon', () => [
  shape('circle', { cx: 12, cy: 12, r: 9 }),
  detail(
    'M12 3c2.7 2.5 4.2 5.7 4.2 9s-1.5 6.5-4.2 9c-2.7-2.5-4.2-5.7-4.2-9S9.3 5.5 12 3z',
  ),
  detail('M3 12h18'),
  detail('M4.4 7.6h15.2'),
  detail('M4.4 16.4h15.2'),
])
