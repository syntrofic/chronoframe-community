<script setup lang="ts">
import type { GalleryProfile } from '../composables/useGallery'

definePageMeta({ layout: false })
useHead({ title: '初始化你的画廊' })

interface OnboardingState {
  username: string
  initialized: boolean
  profile: GalleryProfile
}

const { state, fetch: fetchSession } = useUserSession()
const { headers } = useGallery()
const requestFetch = useRequestFetch()

if (!state.value?.id) {
  await navigateTo('/', { replace: true })
}

const remote = await requestFetch<OnboardingState>('/api/onboarding', {
  headers: headers(),
}).catch(() => null)
if (!remote) {
  throw createError({ statusCode: 503, statusMessage: '初始化服务暂不可用' })
}
if (remote.initialized && state.value?.username) {
  await navigateTo('/' + encodeURIComponent(state.value.username) + '/', {
    replace: true,
  })
}

const form = reactive({
  displayName: remote.profile.displayName || '',
  username: remote.username,
  author: remote.profile.author || '',
  slogan: remote.profile.slogan || '',
  homeView: remote.profile.homeView || 'photos',
})
const submitting = ref(false)
const errorMessage = ref('')
const usernamePattern = /^[a-z0-9][a-z0-9-]{0,47}$/
const usernameHint = computed(() => {
  const value = form.username.trim()
  if (!value) return '画廊地址不能为空。'
  if (!usernamePattern.test(value))
    return '只能使用小写英文、数字和连字符，且不能以连字符开头。'
  return ''
})
const canSubmit = computed(
  () =>
    form.displayName.trim().length > 0 &&
    form.displayName.trim().length <= 60 &&
    !usernameHint.value &&
    !submitting.value,
)

function normalizeUsername() {
  form.username = form.username
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9-]+/g, '-')
    .replace(/-+/g, '-')
    .replace(/^-/, '')
    .slice(0, 48)
}

async function submit() {
  normalizeUsername()
  if (!canSubmit.value) return
  submitting.value = true
  errorMessage.value = ''
  try {
    const result = await $fetch<{ username: string }>('/api/onboarding', {
      method: 'POST',
      headers: headers(),
      body: {
        displayName: form.displayName.trim(),
        username: form.username.trim(),
        author: form.author.trim(),
        slogan: form.slogan.trim(),
        homeView: form.homeView,
        theme: 'system',
      },
    })
    await fetchSession()
    await navigateTo('/' + encodeURIComponent(result.username) + '/manage/', {
      replace: true,
    })
  } catch (error: any) {
    errorMessage.value =
      error?.data?.error === 'username_unavailable'
        ? '这个画廊地址已被使用，请换一个。'
        : error?.data?.error === 'invalid_profile'
          ? '请检查名称、署名和简介的长度。'
          : '初始化没有完成，请稍后重试。'
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <main
    class="min-h-svh bg-[#f5f6ef] text-neutral-950 dark:bg-neutral-950 dark:text-neutral-50"
  >
    <div
      class="mx-auto grid min-h-svh w-full max-w-6xl items-center gap-10 px-5 py-10 lg:grid-cols-[0.9fr_1.1fr] lg:px-10"
    >
      <section class="space-y-6">
        <div
          class="inline-flex items-center gap-2 rounded-full border border-[#bfd3c1] bg-white/70 px-3 py-1 text-sm text-[#234c40] dark:border-[#234c40] dark:bg-white/5 dark:text-[#bfd3c1]"
        >
          <UIcon
            name="tabler:sparkles"
            class="size-4"
          />
          首次登录初始化
        </div>
        <div class="space-y-4">
          <h1
            class="max-w-xl text-4xl font-semibold tracking-tight sm:text-5xl"
          >
            给你的公益画廊一个名字。
          </h1>
          <p
            class="max-w-xl text-base leading-7 text-neutral-600 dark:text-neutral-400"
          >
            画廊名称用于公开展示，画廊地址用于访问链接。填写完成后即可开始上传照片、整理相册，并选择要公开分享的内容。
          </p>
        </div>
        <div
          class="rounded-2xl border border-[#bfd3c1] bg-white/75 p-5 text-sm leading-6 text-neutral-700 shadow-sm dark:border-neutral-800 dark:bg-white/5 dark:text-neutral-300"
        >
          <h2 class="mb-3 font-medium text-[#234c40] dark:text-[#bfd3c1]">
            公开前请知悉
          </h2>
          <ul class="space-y-2">
            <li class="flex gap-2">
              <UIcon
                name="tabler:shield-check"
                class="mt-1 size-4 shrink-0"
              />只有你主动公开的相册才会对访客展示。
            </li>
            <li class="flex gap-2">
              <UIcon
                name="tabler:eye-search"
                class="mt-1 size-4 shrink-0"
              />公开展示的名称、简介、照片和相册文字会经过内容审核。
            </li>
            <li class="flex gap-2">
              <UIcon
                name="tabler:map-pin-off"
                class="mt-1 size-4 shrink-0"
              />访客不会看到照片的精确 GPS 坐标。
            </li>
            <li class="flex gap-2">
              <UIcon
                name="tabler:copyright"
                class="mt-1 size-4 shrink-0"
              />请只上传你拥有版权或合法使用权的作品。
            </li>
          </ul>
        </div>
      </section>

      <form
        class="rounded-3xl border border-neutral-200 bg-white p-6 shadow-xl shadow-neutral-900/5 sm:p-8 dark:border-neutral-800 dark:bg-neutral-900"
        @submit.prevent="submit"
      >
        <div class="space-y-6">
          <UFormField
            label="画廊公开名称"
            required
            help="1–60 个字符，可使用中文。例如：山与海公益影像"
          >
            <UInput
              v-model="form.displayName"
              size="xl"
              maxlength="60"
              autofocus
              placeholder="输入画廊名称"
              class="w-full"
            />
          </UFormField>

          <UFormField
            label="画廊地址"
            required
            :error="usernameHint || undefined"
            help="初始化后不建议修改。只使用小写英文、数字和连字符。"
          >
            <div
              class="flex items-center overflow-hidden rounded-md border border-neutral-300 bg-white focus-within:border-primary-500 dark:border-neutral-700 dark:bg-neutral-950"
            >
              <span
                class="border-r border-neutral-200 px-3 py-2 text-sm text-neutral-500 dark:border-neutral-800"
                >/</span
              >
              <input
                v-model="form.username"
                class="min-w-0 flex-1 bg-transparent px-3 py-2 text-sm outline-none"
                maxlength="48"
                autocapitalize="none"
                autocomplete="off"
                spellcheck="false"
                @blur="normalizeUsername"
              />
            </div>
          </UFormField>

          <UFormField
            label="公开署名"
            help="选填。用于页脚与作者信息，可填写个人或机构名称。"
          >
            <UInput
              v-model="form.author"
              maxlength="80"
              placeholder="例如：联觉律动公益项目组"
              class="w-full"
            />
          </UFormField>

          <UFormField
            label="一句话简介"
            help="选填。用于首页副标题、分享描述和搜索摘要。"
          >
            <UTextarea
              v-model="form.slogan"
              maxlength="160"
              :rows="3"
              placeholder="记录乡村、旅途与日常生活中的光。"
              class="w-full"
            />
          </UFormField>

          <UFormField label="首页默认呈现">
            <div class="grid gap-3 sm:grid-cols-2">
              <label
                v-for="option in [
                  {
                    value: 'photos',
                    title: '照片墙',
                    text: '访客先看到公开照片',
                  },
                  {
                    value: 'albums',
                    title: '相册列表',
                    text: '访客先看到公开相册',
                  },
                ]"
                :key="option.value"
                class="cursor-pointer rounded-xl border p-4 transition"
                :class="
                  form.homeView === option.value
                    ? 'border-[#234c40] bg-[#234c40]/5'
                    : 'border-neutral-200 hover:border-neutral-300 dark:border-neutral-800'
                "
              >
                <input
                  v-model="form.homeView"
                  type="radio"
                  class="sr-only"
                  :value="option.value"
                />
                <span class="block font-medium">{{ option.title }}</span>
                <span class="mt-1 block text-sm text-neutral-500">{{
                  option.text
                }}</span>
              </label>
            </div>
          </UFormField>

          <p
            v-if="errorMessage"
            class="rounded-md border border-error-200 bg-error-50 px-3 py-2 text-sm text-error-700 dark:border-error-900 dark:bg-error-950 dark:text-error-300"
            role="alert"
          >
            {{ errorMessage }}
          </p>

          <UButton
            type="submit"
            size="xl"
            block
            color="neutral"
            :loading="submitting"
            :disabled="!canSubmit"
          >
            完成初始化并进入后台
          </UButton>
        </div>
      </form>
    </div>
  </main>
</template>
