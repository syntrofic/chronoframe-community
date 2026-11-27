<script setup lang="ts">
const route = useRoute()
const request = useRequestFetch()
const owner = encodeURIComponent(String(route.params.user))
const { username } = await request<{ username: string }>('/api/legacy/' + owner)
await navigateTo(
  {
    path:
      '/' +
      encodeURIComponent(username) +
      '/albums/' +
      encodeURIComponent(String(route.params.album)),
    query: route.query,
  },
  {
    redirectCode: 308,
    replace: true,
  },
)
</script>

<template><div /></template>
