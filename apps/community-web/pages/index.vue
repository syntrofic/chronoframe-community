<script setup lang="ts">
// 登录/介绍页：Astryx login-split 模板，用 Vue 3 移植版 @syntrofic/core 搭建。
// Astryx 的 reset.css 等样式是全局的，只随本页加载；站内跳转进入本页会改为整页跳转，
// 见 middleware/landing-hard-nav.global.ts。
import {
  ArrowRightIcon,
  GiftIcon,
  GlobeAltIcon,
  PhotoIcon,
  SignalIcon,
  SparklesIcon,
} from '../lib/landing-icons'
import { Theme } from '@syntrofic/core/theme'
import { AppShell } from '@syntrofic/core/AppShell'
import { HStack, StackItem, VStack } from '@syntrofic/core/Stack'
import { Grid } from '@syntrofic/core/Grid'
import { Center } from '@syntrofic/core/Center'
import { Card } from '@syntrofic/core/Card'
import { Section } from '@syntrofic/core/Section'
import { Text } from '@syntrofic/core/Text'
import { Icon } from '@syntrofic/core/Icon'
import { TextInput } from '@syntrofic/core/TextInput'
import { Button } from '@syntrofic/core/Button'
import { Link } from '@syntrofic/core/Link'
import { Banner } from '@syntrofic/core/Banner'
import '@syntrofic/core/reset.css'
import '@syntrofic/core/styles.css'
import '~/assets/astryx/theme-neutral.css'
import '~/assets/astryx/fonts.css'

definePageMeta({ layout: false })
useHead({ title: '公益相册' })

const { state, fetch: fetchSession } = useUserSession()
const route = useRoute()
const sourceUrl = useRuntimeConfig().public.gallery.sourceUrl

// Neutral 是已构建主题：样式由上面的 theme-neutral.css 提供，这里只输出作用域属性。
const theme = { name: 'neutral', __built: true, tokens: {} } as never
const columns = { minWidth: 240, repeat: 'fit' } as const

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
  { icon: GiftIcon, label: '免费' },
  { icon: SignalIcon, label: '大陆网络优化' },
  { icon: GlobeAltIcon, label: '国际网络优化' },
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
      <Center
        axis="both"
        :padding="6"
        class="login-split"
      >
        <VStack
          :gap="4"
          width="100%"
        >
          <div class="login-split__card">
            <Card
              :padding="0"
              width="100%"
            >
              <Grid
                :columns="columns"
                :gap="8"
                align="stretch"
                class="login-split__grid"
              >
                <Section
                  variant="transparent"
                  :padding="0"
                  height="100%"
                >
                  <VStack
                    :gap="4"
                    height="100%"
                  >
                    <HStack
                      :gap="2"
                      v-align="center"
                    >
                      <Icon :icon="PhotoIcon" />
                      <Text
                        type="body"
                        weight="bold"
                        >ChronoFrame 公益相册</Text
                      >
                    </HStack>

                    <StackItem size="fill">
                      <Center
                        axis="vertical"
                        height="100%"
                      >
                        <VStack
                          :gap="4"
                          h-align="stretch"
                          width="100%"
                        >
                          <VStack
                            :gap="1"
                            class="login-split__headline"
                          >
                            <Text
                              type="display-1"
                              as="h1"
                              text-wrap="nowrap"
                              class="login-split__title"
                              >尽情展示您的作品！</Text
                            >
                            <Text
                              type="body"
                              color="secondary"
                              size="sm"
                            >
                              我们提供免费的画廊服务。您的图片上线前会自动交由审核模块审核。
                            </Text>
                          </VStack>

                          <Text
                            type="supporting"
                            color="secondary"
                          >
                            统一登录入口，支持注册新账号
                          </Text>

                          <Button
                            :label="primary.label"
                            variant="primary"
                            size="lg"
                            :icon="primary.icon"
                            :href="primary.href"
                            :is-disabled="primary.isDisabled"
                            data-landing-action="primary"
                          />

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

                          <HStack
                            :gap="5"
                            wrap="wrap"
                            aria-label="服务特点"
                            class="login-split__facts"
                          >
                            <HStack
                              v-for="fact in facts"
                              :key="fact.label"
                              :gap="2"
                              v-align="center"
                            >
                              <Icon
                                :icon="fact.icon"
                                color="secondary"
                                size="lg"
                                class="login-split__fact-icon"
                              />
                              <Text
                                type="supporting"
                                weight="semibold"
                              >
                                {{ fact.label }}
                              </Text>
                            </HStack>
                          </HStack>

                          <VStack
                            v-if="state?.dev_sessions && !state.username"
                            :gap="3"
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
                        </VStack>
                      </Center>
                    </StackItem>

                    <Text
                      type="supporting"
                      color="secondary"
                    >
                      <Link
                        href="/demo/"
                        type="supporting"
                        >公开风景示例</Link
                      >
                    </Text>
                  </VStack>
                </Section>

                <!--
                  封面图：只替换下面两个文件即可换图，不必改代码。
                  桌面（两栏，容器 4:5）：public/images/gallery-cover-portrait.webp，建议 900×1125
                  手机（堆叠，容器 16:10，视口 ≤623px）：public/images/gallery-cover-landscape.webp，建议 1000×625
                  图片用 object-fit: cover 铺满。当前是未登录拍摄的 https://gallery.syntrofic.com/demo/ 真机截图。
                -->
                <div class="login-split__image">
                  <Card
                    variant="transparent"
                    :padding="0"
                    class="login-split__cover"
                  >
                    <picture>
                      <source
                        media="(max-width: 623px)"
                        srcset="/images/gallery-cover-landscape.webp"
                        width="1000"
                        height="625"
                      />
                      <img
                        src="/images/gallery-cover-portrait.webp"
                        width="900"
                        height="1125"
                        alt="公益相册公开风景示例页的真实界面：瀑布、湖泊与雪山照片墙"
                        fetchpriority="high"
                        decoding="async"
                      />
                    </picture>
                  </Card>
                </div>
              </Grid>
            </Card>
          </div>

          <VStack h-align="center">
            <Text
              type="supporting"
              color="secondary"
            >
              由
              <Link
                href="https://www.syntrofic.com"
                is-external-link
                type="supporting"
              >
                上海联觉律动科技有限公司
              </Link>
              （Syntrofic）提供服务 ·
              <Link
                href="mailto:contact@syntrofic.com"
                type="supporting"
              >
                contact@syntrofic.com
              </Link>
            </Text>
            <Link
              :href="sourceUrl"
              is-external-link
              type="supporting"
            >
              本版本源代码 · AGPL-3.0
            </Link>
          </VStack>
        </VStack>
      </Center>
    </AppShell>
  </Theme>
</template>

<style scoped>
.login-split {
  min-block-size: 100%;
  background: var(--color-background-body);
}
.login-split__card {
  inline-size: 100%;
  max-inline-size: 1000px;
  margin-inline: auto;
  container: login-split / inline-size;
}
.login-split__card :deep(.login-split__headline) {
  inline-size: 100%;
  min-inline-size: 0;
}
/* :deep — Astryx Text root does not get this page's scoped data-v. */
.login-split__card :deep(.login-split__title[data-type='display-1']) {
  display: block;
  max-inline-size: 100%;
  white-space: nowrap;
  text-wrap: nowrap;
  font-size: clamp(1.0625rem, 7.2vw, var(--text-display-1-size));
  line-height: 1.25;
}
.login-split__facts :deep(.login-split__fact-icon) {
  width: 2.5rem;
  height: 2.5rem;
}
.login-split__grid {
  padding: var(--spacing-8);
}
.login-split__image {
  position: relative;
  inline-size: 100%;
  aspect-ratio: 4 / 5;
}
.login-split__image :deep(.login-split__cover) {
  position: absolute;
  inset: 0;
  inline-size: 100%;
  block-size: 100%;
}
.login-split__image :deep(picture),
.login-split__image :deep(img) {
  display: block;
  inline-size: 100%;
  block-size: 100%;
  object-fit: cover;
  object-position: center;
}
@container login-split (max-width: 575px) {
  .login-split__grid {
    padding: var(--spacing-4);
  }
  .login-split__image {
    order: -1;
    aspect-ratio: 16 / 10;
  }
}
</style>
