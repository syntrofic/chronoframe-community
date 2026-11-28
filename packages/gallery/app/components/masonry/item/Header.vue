<script lang="ts" setup>
const isCommunityGallery =
  useRuntimeConfig().public.gallery.accountPaths === true
defineProps<{
  stats?: {
    total: number
    dateRange: {
      start: string | undefined
      end: string | undefined
    } | null
  }
  dateRangeText: string
}>()
</script>

<template>
  <div class="relative w-full overflow-hidden">
    <div
      class="absolute inset-0 -z-10 scale-110 bg-cover bg-center opacity-35 blur-3xl"
      :style="{
        backgroundImage: `url(${getSetting('app:avatarUrl') || '/web-app-manifest-192x192.png'})`,
      }"
    ></div>
    <div
      class="absolute inset-0 -z-10 bg-white/50 dark:bg-neutral-900/50"
    ></div>
    <div class="flex flex-col items-center gap-2 py-6 pb-0">
      <AuthState>
        <template #default="{ loggedIn, clear }">
          <MasonryItemHeaderIdentity
            variant="embedded"
            :logged-in="loggedIn"
          />
          <MasonryItemHeaderStats
            variant="embedded"
            :total="stats?.total"
            :date-range-text="dateRangeText"
          />
          <MasonryItemActions
            :logged-in="loggedIn"
            :clear="clear"
            class="gap-0 rounded-full bg-white/30 p-1 dark:bg-neutral-900/50"
          />
        </template>
      </AuthState>
      <MasonryItemHeaderSocialLinks variant="embedded" />
      <MasonryItemHeaderFooter variant="embedded" />
      <div
        v-if="isCommunityGallery"
        class="w-full border-t border-neutral-200/70 bg-neutral-100/55 px-3 py-1.5 text-center text-[10px] leading-4 text-neutral-500 dark:border-neutral-800 dark:bg-neutral-950/45 dark:text-neutral-500"
      >
        由
        <a
          href="https://www.syntrofic.com"
          target="_blank"
          rel="noreferrer"
          class="font-medium text-neutral-600 underline decoration-neutral-300 underline-offset-2 hover:text-neutral-800 dark:text-neutral-400 dark:decoration-neutral-700 dark:hover:text-neutral-200"
          >上海联觉律动科技有限公司</a
        >（Syntrofic）提供服务 ·
        <a
          href="mailto:contact@syntrofic.com"
          class="underline decoration-neutral-300 underline-offset-2 hover:text-neutral-800 dark:decoration-neutral-700 dark:hover:text-neutral-200"
          >contact@syntrofic.com</a
        >
      </div>
    </div>
  </div>
</template>
