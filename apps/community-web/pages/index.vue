<script setup lang="ts">
// 登录/介绍页：Astryx login-split 模板，用 Vue 3 移植版 @syntrofic/core 搭建。
// Astryx 的 reset.css 等样式是全局的，只随本页加载；站内跳转进入本页会改为整页跳转，
// 见 middleware/landing-hard-nav.global.ts。
import {
  ArrowRightIcon,
  HeartIcon,
  LockClosedIcon,
  PhotoIcon,
  ShieldCheckIcon,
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
  { icon: ShieldCheckIcon, label: '公开前审核' },
  { icon: LockClosedIcon, label: '未分享不公开' },
  { icon: HeartIcon, label: '免费公益服务' },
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
                          <VStack :gap="1">
                            <Text
                              type="display-1"
                              as="h1"
                            >
                              把照片整理成一座公开画廊。
                            </Text>
                            <Text
                              type="body"
                              color="secondary"
                              size="sm"
                            >
                              上传作品，整理照片墙和相册，再决定哪些内容公开。公开前会经过审核，未分享的照片仍然只属于你。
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

                <!-- 封面：absolute 铺满单元格 + object-fit: cover，任何宽高比都不留白、不变形。 -->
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
                        alt="公开风景照片组成的相册照片墙：瀑布、湖泊与雪山"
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
