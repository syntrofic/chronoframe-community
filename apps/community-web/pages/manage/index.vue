<script setup lang="ts">
const { state } = useUserSession()
await navigateTo(
  state.value?.username
    ? state.value.initialized
      ? '/' + encodeURIComponent(state.value.username) + '/manage/'
      : '/onboarding'
    : '/',
  { replace: true },
)
</script>

<template><div /></template>
