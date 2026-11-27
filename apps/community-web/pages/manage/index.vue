<script setup lang="ts">
const { state } = useUserSession()
await navigateTo(
  state.value?.username
    ? '/' + encodeURIComponent(state.value.username) + '/manage/'
    : '/',
  { replace: true },
)
</script>

<template><div /></template>
