<script setup lang="ts">
// 登录/介绍页，用 Vue 3 移植版 @syntrofic/core（Astryx）的 Button / Text / Link / Banner / Theme 搭建。
// 提供三套整页方案，用查询参数切换：?layout=a|b|c，缺省为 a（推荐）。
// 方案只改 CSS（html[data-landing-layout]），DOM 完全一致，所以静态预览也能先于渲染切换而不触发 hydration 差异。
// Astryx 的 reset.css 等样式是全局的，只随本页加载；站内跳转进入本页会改为整页跳转，
// 见 middleware/landing-hard-nav.global.ts。
import {
  ArrowRightIcon,
  FactFreeIcon,
  FactGlobalIcon,
  FactMainlandIcon,
  PhotoIcon,
  SparklesIcon,
} from '../lib/landing-icons'
import { Theme } from '@syntrofic/core/theme'
import { AppShell } from '@syntrofic/core/AppShell'
import { Text } from '@syntrofic/core/Text'
import { TextInput } from '@syntrofic/core/TextInput'
import { Button } from '@syntrofic/core/Button'
import { Link } from '@syntrofic/core/Link'
import { Banner } from '@syntrofic/core/Banner'
import { VStack } from '@syntrofic/core/Stack'
import '@syntrofic/core/reset.css'
import '@syntrofic/core/styles.css'
import '~/assets/astryx/theme-neutral.css'
import '~/assets/astryx/fonts.css'

definePageMeta({ layout: false })

const LAYOUTS = ['a', 'b', 'c'] as const
type Layout = (typeof LAYOUTS)[number]
const DEFAULT_LAYOUT: Layout = 'a'

const { state, fetch: fetchSession } = useUserSession()
const route = useRoute()
const sourceUrl = useRuntimeConfig().public.gallery.sourceUrl

const layout = computed<Layout>(() => {
  const raw = route.query.layout
  const value = Array.isArray(raw) ? raw[0] : raw
  return LAYOUTS.find((item) => item === value) ?? DEFAULT_LAYOUT
})

// htmlAttrs 让 SSR 直接输出正确方案；内联脚本让「预先烘焙的静态 HTML」也能在首次绘制前切换。
useHead({
  title: '公益相册',
  htmlAttrs: { 'data-landing-layout': layout },
  script: [
    {
      innerHTML:
        "(function(){try{var l=new URLSearchParams(location.search).get('layout');if(l==='a'||l==='b'||l==='c')document.documentElement.setAttribute('data-landing-layout',l)}catch(e){}})()",
      tagPosition: 'head',
    },
  ],
})

// Neutral 是已构建主题：样式由上面的 theme-neutral.css 提供，这里只输出作用域属性。
const theme = { name: 'neutral', __built: true, tokens: {} } as never

const devToken = ref('')
const isConnecting = ref(false)

const primary = computed(() => {
  const user = state.value?.username
  if (user && state.value?.initialized) {
    return {
      icon: PhotoIcon,
      label: '进入我的图库',
      href: '/' + encodeURIComponent(user) + '/',
      isDisabled: false,
    }
  }
  if (user && state.value?.initialized === false) {
    return {
      icon: SparklesIcon,
      label: '完成画廊初始化',
      href: '/onboarding',
      isDisabled: false,
    }
  }
  return {
    icon: ArrowRightIcon,
    label: '登录或注册',
    href: '/api/auth/login',
    isDisabled: !state.value?.casdoor_available,
  }
})

const loginFailed = computed(() => route.query.login === 'failed')
const loginUnavailable = computed(
  () =>
    !state.value?.username &&
    !state.value?.casdoor_available &&
    !state.value?.dev_sessions,
)

const facts = [
  { icon: FactFreeIcon, label: '免费' },
  { icon: FactMainlandIcon, label: '大陆网络优化' },
  { icon: FactGlobalIcon, label: '国际网络优化' },
]

async function connectDevSession() {
  const token = devToken.value.trim()
  if (!token) return
  isConnecting.value = true
  try {
    sessionStorage.setItem('gallery-dev-session', token)
    await fetchSession()
  } finally {
    isConnecting.value = false
  }
}
</script>

<template>
  <Theme :theme="theme">
    <AppShell
      height="fill"
      variant="wash"
      :content-padding="0"
    >
      <div class="landing">
        <div class="landing__inner">
          <main class="landing__card">
            <section class="landing__content">
              <div class="landing__brand">
                <span
                  class="landing__brand-mark"
                  aria-hidden="true"
                >
                  <PhotoIcon />
                </span>
                <span>ChronoFrame 公益相册</span>
              </div>

              <div class="landing__main">
                <div class="landing__headline">
                  <Text
                    type="display-1"
                    as="h1"
                    text-wrap="nowrap"
                    class="landing__title"
                    >尽情展示您的作品！</Text
                  >
                  <Text
                    type="body"
                    color="secondary"
                    size="sm"
                    class="landing__lead"
                  >
                    <span class="landing__lead-part"
                      >我们提供免费的画廊服务。</span
                    >
                    <span class="landing__lead-part"
                      >您的图片上线前会自动交由审核模块审核。</span
                    >
                  </Text>
                </div>

                <p class="landing__hint">统一登录入口，支持注册新账号</p>

                <div class="landing__actions">
                  <Button
                    :label="primary.label"
                    variant="primary"
                    size="lg"
                    :icon="primary.icon"
                    :href="primary.href"
                    :is-disabled="primary.isDisabled"
                    data-landing-action="primary"
                  />
                  <a
                    class="landing__demo"
                    href="/demo/"
                  >
                    公开风景示例
                    <ArrowRightIcon aria-hidden="true" />
                  </a>
                </div>

                <Banner
                  v-if="loginFailed"
                  status="error"
                  title="登录未完成，请重试。"
                />
                <Banner
                  v-else-if="loginUnavailable"
                  status="info"
                  title="登录暂不可用，请稍后重试。"
                />

                <ul
                  class="landing-facts"
                  aria-label="服务特点"
                >
                  <li
                    v-for="(fact, index) in facts"
                    :key="fact.label"
                    class="landing-fact"
                    :style="{ '--i': index }"
                  >
                    <span class="landing-fact__badge">
                      <component :is="fact.icon" />
                    </span>
                    <span class="landing-fact__label">{{ fact.label }}</span>
                  </li>
                </ul>

                <VStack
                  v-if="state?.dev_sessions && !state.username"
                  :gap="3"
                  class="landing__dev"
                >
                  <TextInput
                    v-model:value="devToken"
                    label="开发会话"
                    type="password"
                    is-required
                  />
                  <Button
                    label="连接"
                    variant="secondary"
                    :is-loading="isConnecting"
                    @click="connectDevSession"
                  />
                </VStack>
              </div>
            </section>

            <!--
              配图：真实浏览器窗口 + 任务栏日期的桌面整屏截图（16:10，1600×1000），
              手机宽度（≤640px）换成带外框和状态栏的 /demo/ 截图（836×1728，透明底）。
              都按原始比例完整显示，不裁切不拉伸；容器只提供背景和留白。
              换图只需覆盖 public/images/gallery-shot-desktop.webp 与 gallery-shot-phone.webp。
            -->
            <section
              class="landing__stage"
              aria-label="示例相册截图"
            >
              <div class="landing__shots">
                <div class="landing__shot">
                  <picture>
                    <source
                      media="(max-width: 640px)"
                      srcset="/images/gallery-shot-phone.webp"
                      width="836"
                      height="1728"
                    />
                    <img
                      src="/images/gallery-shot-desktop.webp"
                      width="1600"
                      height="1000"
                      alt="公益相册公开示例页在桌面浏览器中的实际截图，包含浏览器窗口和系统任务栏"
                      fetchpriority="high"
                      decoding="async"
                    />
                  </picture>
                </div>
                <img
                  class="landing__phone"
                  src="/images/gallery-shot-phone.webp"
                  width="836"
                  height="1728"
                  alt="公开示例页在手机浏览器中的实际截图"
                  loading="lazy"
                  decoding="async"
                />
              </div>
            </section>
          </main>

          <footer class="landing-foot">
            <div class="landing-foot__col landing-foot__col--provider">
              <span class="landing-foot__label">服务方</span>
              <p class="landing-foot__text">
                由
                <Link
                  href="https://www.syntrofic.com"
                  is-external-link
                  type="supporting"
                >
                  上海联觉律动科技有限公司
                </Link>
                （Syntrofic）提供服务
              </p>
            </div>
            <div class="landing-foot__col landing-foot__col--contact">
              <span class="landing-foot__label">联系</span>
              <p class="landing-foot__text">
                <Link
                  href="mailto:contact@syntrofic.com"
                  type="supporting"
                >
                  contact@syntrofic.com
                </Link>
              </p>
            </div>
            <div class="landing-foot__col landing-foot__col--source">
              <span class="landing-foot__label">源码</span>
              <p class="landing-foot__text">
                <Link
                  :href="sourceUrl"
                  is-external-link
                  type="supporting"
                >
                  本版本源代码 · AGPL-3.0
                </Link>
              </p>
            </div>
          </footer>
        </div>
      </div>
    </AppShell>
  </Theme>
</template>

<style>
/*
  类名统一用 landing 前缀。未使用 scoped：Astryx 的 Text / Button / Link 根节点拿不到本页的 data-v，
  scoped 选择器会匹配不上。方案切换器是 html[data-landing-layout]，缺省即方案 A。
*/
.landing {
  --landing-ring: 0 0 0 1px var(--color-border);
  --landing-title-max: var(--text-display-1-size, 2.625rem);
  --ic-stroke: 1.5;
  box-sizing: border-box;
  display: flex;
  align-items: center;
  justify-content: center;
  min-block-size: 100%;
  padding: clamp(12px, 3vw, 40px) clamp(12px, 3vw, 32px);
  background: var(--color-background-body);
  color: var(--color-text-primary);
}
.landing *,
.landing *::before,
.landing *::after {
  box-sizing: border-box;
}
.landing__inner {
  display: flex;
  flex-direction: column;
  gap: 18px;
  inline-size: 100%;
  max-inline-size: 1080px;
  min-inline-size: 0;
}

/* ---------- 卡片：左文右图 ---------- */
.landing__card {
  display: grid;
  grid-template-columns: minmax(0, 5fr) minmax(0, 7fr);
  overflow: hidden;
  border-radius: 24px;
  background: var(--color-background-surface);
  box-shadow:
    var(--landing-ring),
    0 1px 2px rgb(0 0 0 / 0.04),
    0 24px 48px -24px rgb(0 0 0 / 0.18);
  animation: landing-fade 0.5s ease both;
}
.landing__content {
  display: flex;
  flex-direction: column;
  gap: 24px;
  min-inline-size: 0;
  padding: 36px 40px 40px;
}
.landing__brand {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 14px;
  font-weight: 700;
  line-height: 1.2;
}
.landing__brand-mark {
  display: grid;
  flex: none;
  place-items: center;
  inline-size: 28px;
  block-size: 28px;
  border-radius: 8px;
  background: var(--color-text-primary);
  color: var(--color-background-surface);
}
.landing__brand-mark svg {
  inline-size: 16px;
  block-size: 16px;
}
.landing__main {
  display: flex;
  flex-direction: column;
  gap: 20px;
  margin-block: auto;
  min-inline-size: 0;
}
.landing__headline {
  container-type: inline-size;
  display: flex;
  flex-direction: column;
  gap: 10px;
  inline-size: 100%;
  min-inline-size: 0;
}
/* 标题 9 个字符 = 9em，一行放得下的字号 ≤ 容器宽 / 9；cqi 不支持时退回 vw。 */
.landing .landing__title[data-type='display-1'] {
  display: block;
  margin: 0;
  max-inline-size: 100%;
  white-space: nowrap;
  text-wrap: nowrap;
  font-size: clamp(1.0625rem, 7.2vw, var(--landing-title-max));
  font-size: clamp(1.0625rem, 10.4cqi, var(--landing-title-max));
  line-height: 1.2;
  letter-spacing: -0.01em;
}
.landing .landing__lead {
  max-inline-size: 36em;
  line-height: 1.65;
}
.landing .landing__lead-part {
  display: inline-block;
}
.landing__hint {
  margin: 0;
  color: var(--color-text-secondary);
  font-size: 13px;
  line-height: 1.5;
}
.landing__actions {
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.landing__demo {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  align-self: flex-start;
  color: var(--color-text-primary);
  font-size: 13.5px;
  font-weight: 600;
  line-height: 1.4;
  text-decoration: underline;
  text-decoration-color: var(--color-border-emphasized);
  text-underline-offset: 4px;
  transition: text-decoration-color 0.2s ease;
}
.landing__demo svg {
  inline-size: 14px;
  block-size: 14px;
  transition: transform 0.2s ease;
}
.landing__demo:hover {
  text-decoration-color: currentColor;
}
.landing__demo:hover svg {
  transform: translateX(3px);
}

/* ---------- 服务特点 + 图标（方案 A：线性描边 + 浅色圆角底板） ---------- */
.landing-facts {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 12px;
  margin: 4px 0 0;
  padding: 0;
  list-style: none;
}
.landing-fact {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 10px;
  min-inline-size: 0;
  animation: landing-rise 0.55s cubic-bezier(0.2, 0.7, 0.2, 1) both;
  animation-delay: calc(var(--i, 0) * 70ms + 160ms);
}
.landing-fact__badge {
  display: grid;
  flex: none;
  place-items: center;
  inline-size: 56px;
  block-size: 56px;
  border-radius: 17px;
  background: var(--color-background-body);
  color: var(--color-text-primary);
  box-shadow:
    inset 0 0 0 1px var(--color-border),
    0 1px 2px rgb(0 0 0 / 0.05);
  transition:
    transform 0.25s cubic-bezier(0.2, 0.7, 0.2, 1),
    box-shadow 0.25s ease;
}
.landing-fact:hover .landing-fact__badge {
  transform: translateY(-2px);
  box-shadow:
    inset 0 0 0 1px var(--color-border-emphasized),
    0 8px 16px -8px rgb(0 0 0 / 0.25);
}
.landing-fact__badge svg {
  inline-size: 30px;
  block-size: 30px;
}
.landing-fact__label {
  font-size: 13px;
  font-weight: 600;
  line-height: 1.4;
}
.ic {
  display: block;
  overflow: visible;
}
.ic-shape {
  fill: var(--ic-fill, none);
  stroke: currentColor;
  stroke-width: var(--ic-stroke, 1.5);
}
.ic-detail {
  fill: none;
  stroke: var(--ic-detail, currentColor);
  stroke-width: var(--ic-stroke, 1.5);
}

/* ---------- 配图舞台 ---------- */
.landing__stage {
  display: flex;
  align-items: center;
  justify-content: center;
  min-inline-size: 0;
  margin: 12px;
  padding: 28px;
  border-radius: 16px;
  background:
    radial-gradient(
      120% 80% at 20% 0%,
      rgb(255 255 255 / 0.7),
      transparent 60%
    ),
    var(--color-background-body);
  box-shadow: inset 0 0 0 1px var(--color-border);
}
.landing__shots {
  position: relative;
  inline-size: 100%;
}
.landing__shot {
  overflow: hidden;
  border-radius: 10px;
  box-shadow:
    0 0 0 1px rgb(0 0 0 / 0.08),
    0 2px 4px rgb(0 0 0 / 0.06),
    0 24px 48px -16px rgb(0 0 0 / 0.35);
}
.landing__shot picture,
.landing__shot img {
  display: block;
  inline-size: 100%;
  block-size: auto;
}
.landing__phone {
  display: none;
}

/* ---------- 页脚（方案 A：细线 + 单行） ---------- */
.landing-foot {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 0;
  padding: 14px 4px 0;
  border-top: 1px solid var(--color-border);
  color: var(--color-text-secondary);
  font-size: 12.5px;
  line-height: 1.5;
}
.landing-foot__col {
  display: flex;
  align-items: center;
  gap: 6px;
}
.landing-foot__col--provider {
  margin-inline-end: auto;
  padding-inline-end: 20px;
}
.landing-foot__col--source {
  padding-inline-start: 16px;
  margin-inline-start: 16px;
  border-inline-start: 1px solid var(--color-border-emphasized);
}
.landing-foot__label {
  display: none;
}
.landing-foot__text {
  margin: 0;
  font-size: inherit;
  line-height: inherit;
}
.landing-foot a {
  font-size: inherit;
  line-height: inherit;
}

/* ---------- 动效 ---------- */
@keyframes landing-fade {
  from {
    opacity: 0;
    transform: translateY(8px);
  }
  to {
    opacity: 1;
    transform: none;
  }
}
@keyframes landing-rise {
  from {
    opacity: 0;
    transform: translateY(10px);
  }
  to {
    opacity: 1;
    transform: none;
  }
}
@media (prefers-reduced-motion: reduce) {
  .landing__card,
  .landing-fact {
    animation: none;
  }
  .landing-fact__badge,
  .landing__demo svg {
    transition: none;
  }
}

/* =====================================================================
   方案 B：居中 Hero · 双色图标 · 三列页脚
   ===================================================================== */
html[data-landing-layout='b'] .landing {
  --landing-title-max: 3.5rem;
  --ic-stroke: 1.6;
}
html[data-landing-layout='b'] .landing__inner {
  max-inline-size: 980px;
  gap: 40px;
}
html[data-landing-layout='b'] .landing__card {
  display: flex;
  flex-direction: column;
  gap: 36px;
  overflow: visible;
  border-radius: 0;
  background: transparent;
  box-shadow: none;
}
html[data-landing-layout='b'] .landing__content {
  align-items: center;
  gap: 28px;
  padding: 0;
  text-align: center;
}
html[data-landing-layout='b'] .landing__brand {
  padding: 6px 16px 6px 7px;
  border-radius: 999px;
  background: var(--color-background-surface);
  box-shadow:
    var(--landing-ring),
    0 1px 2px rgb(0 0 0 / 0.04);
}
html[data-landing-layout='b'] .landing__main {
  align-items: center;
  inline-size: 100%;
  gap: 22px;
  margin: 0;
}
html[data-landing-layout='b'] .landing__headline {
  align-items: center;
  max-inline-size: 640px;
  gap: 14px;
}
html[data-landing-layout='b'] .landing .landing__lead,
html[data-landing-layout='b'] .landing__lead {
  max-inline-size: 30em;
  text-align: center;
}
html[data-landing-layout='b'] .landing__actions {
  flex-direction: row;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 14px 22px;
}
html[data-landing-layout='b'] .landing__demo {
  align-self: center;
}
html[data-landing-layout='b'] .landing-facts {
  inline-size: 100%;
  max-inline-size: 780px;
  gap: 16px;
  margin-top: 14px;
}
html[data-landing-layout='b'] .landing-fact {
  align-items: center;
  gap: 14px;
  padding: 24px 12px 20px;
  border-radius: 18px;
  background: var(--color-background-surface);
  box-shadow:
    var(--landing-ring),
    0 1px 2px rgb(0 0 0 / 0.04);
  transition:
    transform 0.25s cubic-bezier(0.2, 0.7, 0.2, 1),
    box-shadow 0.25s ease;
}
html[data-landing-layout='b'] .landing-fact:hover {
  transform: translateY(-3px);
  box-shadow:
    var(--landing-ring),
    0 16px 28px -14px rgb(0 0 0 / 0.28);
}
html[data-landing-layout='b'] .landing-fact__badge {
  --ic-fill: color-mix(in srgb, var(--color-text-primary) 26%, transparent);
  --ic-detail: var(--color-text-secondary);
  inline-size: 60px;
  block-size: 60px;
  border-radius: 50%;
  background: color-mix(in srgb, var(--color-text-primary) 6%, transparent);
  box-shadow: none;
}
html[data-landing-layout='b'] .landing-fact:hover .landing-fact__badge {
  transform: scale(1.06);
  box-shadow: none;
}
html[data-landing-layout='b'] .landing-fact__badge svg {
  inline-size: 30px;
  block-size: 30px;
}
html[data-landing-layout='b'] .landing-fact__label {
  font-size: 14px;
}
html[data-landing-layout='b'] .landing__stage {
  inline-size: 100%;
  margin: 0;
  padding: clamp(20px, 4.5vw, 52px);
  border-radius: 28px;
  background:
    radial-gradient(90% 70% at 50% 0%, rgb(255 255 255 / 0.8), transparent 70%),
    color-mix(
      in srgb,
      var(--color-text-primary) 5%,
      var(--color-background-body)
    );
}
html[data-landing-layout='b'] .landing__shots {
  max-inline-size: 840px;
  margin-inline: auto;
}
html[data-landing-layout='b'] .landing-foot {
  display: grid;
  grid-template-columns: minmax(0, 1.5fr) minmax(0, 1fr) minmax(0, 1fr);
  gap: 24px;
  padding: 28px 4px 4px;
}
html[data-landing-layout='b'] .landing-foot__col {
  flex-direction: column;
  align-items: flex-start;
  gap: 6px;
  margin: 0;
  padding: 0;
  border: 0;
}
html[data-landing-layout='b'] .landing-foot__label {
  display: block;
  color: var(--color-text-primary);
  font-size: 11.5px;
  font-weight: 700;
  letter-spacing: 0.08em;
}
html[data-landing-layout='b'] .landing-foot__text {
  font-size: 13px;
}

/* =====================================================================
   方案 C：舞台分屏 · 渐变徽章 · 药丸页脚
   ===================================================================== */
html[data-landing-layout='c'] .landing {
  --ic-stroke: 1.7;
}
html[data-landing-layout='c'] .landing__inner {
  max-inline-size: 1140px;
}
html[data-landing-layout='c'] .landing__card {
  grid-template-columns: minmax(0, 5fr) minmax(0, 6fr);
}
html[data-landing-layout='c'] .landing__content {
  padding: 40px 44px 36px;
}
html[data-landing-layout='c'] .landing-facts {
  grid-template-columns: 1fr;
  gap: 0;
  margin-top: 6px;
  border-top: 1px solid var(--color-border);
}
html[data-landing-layout='c'] .landing-fact {
  flex-direction: row;
  align-items: center;
  gap: 16px;
  padding: 12px 0;
  border-bottom: 1px solid var(--color-border);
}
html[data-landing-layout='c'] .landing-fact__badge {
  --ic-fill: rgb(255 255 255 / 0.2);
  --ic-detail: rgb(255 255 255 / 0.8);
  inline-size: 46px;
  block-size: 46px;
  border-radius: 50%;
  background: linear-gradient(145deg, #56565e, #17171a);
  color: #fff;
  box-shadow:
    inset 0 1px 0 rgb(255 255 255 / 0.25),
    inset 0 0 0 1px rgb(255 255 255 / 0.1),
    0 6px 14px -5px rgb(0 0 0 / 0.4);
}
html[data-landing-layout='c'] .landing-fact:hover .landing-fact__badge {
  transform: scale(1.07) rotate(-4deg);
  box-shadow:
    inset 0 1px 0 rgb(255 255 255 / 0.3),
    inset 0 0 0 1px rgb(255 255 255 / 0.12),
    0 10px 18px -6px rgb(0 0 0 / 0.5);
}
html[data-landing-layout='c'] .landing-fact__badge svg {
  inline-size: 26px;
  block-size: 26px;
}
html[data-landing-layout='c'] .landing-fact__label {
  font-size: 14px;
}
html[data-landing-layout='c'] .landing__stage {
  margin: 0;
  padding: 44px 32px 36px;
  border-radius: 0;
  background:
    radial-gradient(110% 80% at 85% 0%, #3d3d44 0%, transparent 62%),
    linear-gradient(160deg, #26262a, #121214);
  box-shadow: none;
}
html[data-landing-layout='c'] .landing__shots {
  padding-block-end: 10%;
}
html[data-landing-layout='c'] .landing__shot {
  inline-size: 88%;
  margin-inline-start: 12%;
  box-shadow:
    0 0 0 1px rgb(255 255 255 / 0.12),
    0 30px 60px -20px rgb(0 0 0 / 0.7);
}
html[data-landing-layout='c'] .landing__phone {
  position: absolute;
  inset-block-end: 0;
  inset-inline-start: 0;
  display: block;
  inline-size: 27%;
  block-size: auto;
  filter: drop-shadow(0 24px 26px rgb(0 0 0 / 0.55));
}
html[data-landing-layout='c'] .landing-foot {
  align-self: center;
  justify-content: center;
  gap: 4px 0;
  max-inline-size: 100%;
  padding: 10px 22px;
  border: 0;
  border-radius: 999px;
  background: var(--color-background-surface);
  box-shadow:
    var(--landing-ring),
    0 1px 2px rgb(0 0 0 / 0.04);
}
html[data-landing-layout='c'] .landing-foot__col--provider {
  margin-inline-end: 0;
  padding-inline-end: 16px;
}

/* ---------- 窄屏 ---------- */
@media (max-width: 860px) {
  .landing__card,
  html[data-landing-layout='c'] .landing__card {
    grid-template-columns: minmax(0, 1fr);
  }
  .landing__content,
  html[data-landing-layout='c'] .landing__content {
    padding: 30px 28px 28px;
  }
  .landing__stage {
    margin: 0 12px 12px;
  }
  html[data-landing-layout='c'] .landing__stage {
    margin: 0;
  }
  html[data-landing-layout='b'] .landing__stage {
    margin: 0;
  }
}
@media (max-width: 640px) {
  .landing__inner {
    gap: 14px;
  }
  .landing__card {
    border-radius: 20px;
  }
  .landing__content,
  html[data-landing-layout='c'] .landing__content {
    gap: 20px;
    padding: 24px 20px 22px;
  }
  .landing__stage {
    margin: 0 10px 10px;
    padding: 22px 16px 18px;
  }
  /* 手机上只放手机外框图：按原始比例居中，不拉伸 */
  .landing__shot {
    overflow: visible;
    border-radius: 0;
    box-shadow: none;
  }
  .landing__shot img {
    inline-size: min(100%, 260px);
    margin-inline: auto;
    filter: drop-shadow(0 18px 22px rgb(0 0 0 / 0.28));
  }
  html[data-landing-layout='c'] .landing__phone {
    display: none;
  }
  html[data-landing-layout='c'] .landing__shots {
    padding-block-end: 0;
  }
  html[data-landing-layout='c'] .landing__shot {
    inline-size: 100%;
    margin-inline-start: 0;
    box-shadow: none;
  }
  html[data-landing-layout='c'] .landing__stage {
    padding: 28px 16px 24px;
  }
  .landing-foot {
    flex-direction: column;
    align-items: flex-start;
    padding-top: 12px;
  }
  .landing-foot__col--provider {
    margin: 0;
    padding: 0;
  }
  .landing-foot__col--source {
    margin: 0;
    padding: 0;
    border: 0;
  }
  .landing-facts {
    gap: 8px;
  }
  .landing-fact__badge {
    inline-size: 46px;
    block-size: 46px;
    border-radius: 14px;
  }
  .landing-fact__badge svg {
    inline-size: 25px;
    block-size: 25px;
  }
  .landing-fact__label {
    font-size: 12.5px;
  }
  /* B：居中 Hero 在手机上收紧，三个特点改成竖排卡片行 */
  html[data-landing-layout='b'] .landing__inner {
    gap: 28px;
  }
  html[data-landing-layout='b'] .landing__card {
    gap: 26px;
    border-radius: 0;
  }
  html[data-landing-layout='b'] .landing__content {
    gap: 22px;
    padding: 4px 0 0;
  }
  html[data-landing-layout='b'] .landing-facts {
    grid-template-columns: 1fr;
    gap: 10px;
  }
  html[data-landing-layout='b'] .landing-fact {
    flex-direction: row;
    gap: 16px;
    padding: 12px 16px;
    text-align: left;
  }
  html[data-landing-layout='b'] .landing-fact__badge {
    inline-size: 48px;
    block-size: 48px;
    border-radius: 50%;
  }
  html[data-landing-layout='b'] .landing-fact__badge svg {
    inline-size: 26px;
    block-size: 26px;
  }
  html[data-landing-layout='b'] .landing__stage {
    border-radius: 22px;
    padding: 24px 16px 20px;
  }
  html[data-landing-layout='b'] .landing-foot {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 18px;
    padding-top: 22px;
  }
  /* C */
  html[data-landing-layout='c'] .landing-fact {
    gap: 14px;
  }
  html[data-landing-layout='c'] .landing-fact__badge {
    inline-size: 44px;
    block-size: 44px;
    border-radius: 50%;
  }
  html[data-landing-layout='c'] .landing-foot {
    align-items: center;
    padding: 14px 18px;
    border-radius: 22px;
    text-align: center;
  }
  html[data-landing-layout='c'] .landing-foot__col {
    justify-content: center;
  }
  html[data-landing-layout='c'] .landing-foot__col--provider {
    padding: 0;
  }
}
</style>
