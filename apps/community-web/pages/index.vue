<script setup lang="ts">
// 登录/介绍页，用 Vue 3 移植版 @syntrofic/core（Astryx）的 Button / Text / Link / Banner / Theme 搭建。
// 版式：左文右图的卡片，右侧是桌面整屏截图加手机截图叠放。
// Astryx 的 reset.css 等样式是全局的，只随本页加载；站内跳转进入本页会改为整页跳转，
// 见 middleware/landing-hard-nav.global.ts。
import {
  ArrowRightIcon,
  BrandMarkIcon,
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

const { state, fetch: fetchSession } = useUserSession()
const route = useRoute()
const sourceUrl = useRuntimeConfig().public.gallery.sourceUrl

useHead({ title: '公益相册' })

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
                  <BrandMarkIcon />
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
              配图：桌面整屏截图（真实浏览器窗口 + 任务栏日期，16:10，1600×1000）与带外框的手机截图
              （836×1728，透明底）叠放，手机压在桌面图右下角。两张图都按原始比例完整显示，不裁切不拉伸；
              容器只提供背景和留白。换图只需覆盖 public/images/gallery-shot-desktop.webp 与 gallery-shot-phone.webp。
            -->
            <section
              class="landing__stage"
              aria-label="示例相册截图"
            >
              <div class="landing__shots">
                <img
                  class="landing__shot landing__shot--desktop"
                  src="/images/gallery-shot-desktop.webp"
                  width="1600"
                  height="1000"
                  alt="公益相册公开示例页在桌面浏览器中的实际截图，包含浏览器窗口和系统任务栏"
                  fetchpriority="high"
                  decoding="async"
                />
                <img
                  class="landing__shot landing__shot--phone"
                  src="/images/gallery-shot-phone.webp"
                  width="836"
                  height="1728"
                  alt="公开示例页在手机浏览器中的实际截图"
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
  scoped 选择器会匹配不上。
*/
.landing {
  --landing-ring: 0 0 0 1px var(--color-border);
  --landing-title-max: var(--text-display-1-size, 2.625rem);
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
  inline-size: 20px;
  block-size: 20px;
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

/* ---------- 服务特点 + 图标（扁平：纯色填充，无渐变、无阴影、无描边底板） ---------- */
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
  --ic-cut: var(--color-background-body);
  display: grid;
  flex: none;
  place-items: center;
  inline-size: 56px;
  block-size: 56px;
  border-radius: 16px;
  background: var(--color-background-body);
  color: var(--color-text-primary);
  transition: transform 0.25s cubic-bezier(0.2, 0.7, 0.2, 1);
}
.landing-fact:hover .landing-fact__badge {
  transform: translateY(-2px);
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
/* 图标语言：24 栅格，实心主体 + 镂空细节 + 同宽线条，端点和转角一律圆角。 */
.ic {
  display: block;
  overflow: visible;
  fill: none;
  stroke: none;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.ic-solid {
  fill: currentColor;
}
.ic-cut {
  fill: none;
  stroke: var(--ic-cut, var(--color-background-body));
  stroke-width: 1.7;
}
.ic-cut-fill {
  fill: var(--ic-cut, var(--color-background-body));
}
.ic-line {
  fill: none;
  stroke: currentColor;
  stroke-width: 1.7;
}
/* 商标：深色圆角方块 + 白色实心相框标记 */
.landing__brand-mark {
  --ic-cut: var(--color-text-primary);
  color: var(--color-background-surface);
}

/* ---------- 配图舞台：桌面图 + 手机图叠放 ---------- */
.landing__stage {
  display: flex;
  align-items: center;
  justify-content: center;
  min-inline-size: 0;
  margin: 12px;
  padding: 28px;
  border-radius: 16px;
  background: var(--color-background-body);
}
.landing__shots {
  position: relative;
  inline-size: 100%;
  max-inline-size: 640px;
  aspect-ratio: 100 / 64;
}
.landing__shot {
  position: absolute;
  display: block;
  block-size: auto;
  max-inline-size: none;
}
.landing__shot--desktop {
  inset-block-start: 0;
  inset-inline-start: 0;
  inline-size: 80%;
  border-radius: 8px;
  box-shadow:
    0 0 0 1px rgb(0 0 0 / 0.08),
    0 18px 36px -18px rgb(0 0 0 / 0.35);
}
.landing__shot--phone {
  inset-block-end: 0;
  inset-inline-end: 0;
  inline-size: 28%;
  filter: drop-shadow(0 14px 18px rgb(0 0 0 / 0.28));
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

/* ---------- 窄屏 ---------- */
@media (max-width: 860px) {
  .landing__card {
    grid-template-columns: minmax(0, 1fr);
  }
  .landing__content {
    padding: 30px 28px 28px;
  }
  .landing__stage {
    margin: 0 12px 12px;
  }
}
@media (max-width: 640px) {
  .landing__inner {
    gap: 14px;
  }
  .landing__card {
    border-radius: 20px;
  }
  .landing__content {
    gap: 20px;
    padding: 24px 20px 22px;
  }
  .landing__stage {
    margin: 0 10px 10px;
    padding: 20px 14px 18px;
  }
  /* 手机宽度：手机图占比加大，仍然压在桌面图右下角 */
  .landing__shots {
    aspect-ratio: 100 / 82;
  }
  .landing__shot--desktop {
    inline-size: 78%;
    border-radius: 6px;
  }
  .landing__shot--phone {
    inline-size: 38%;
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
    inline-size: 26px;
    block-size: 26px;
  }
  .landing-fact__label {
    font-size: 12.5px;
  }
}
</style>
