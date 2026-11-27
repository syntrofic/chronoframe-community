<script setup lang="ts">
const { loggedIn, user, clear, ready } = useUserSession()
</script>

<template>
  <slot
    v-if="ready"
    :logged-in="loggedIn"
    :user="user"
    :clear="clear"
  />
  <slot
    v-else
    name="placeholder"
  />
</template>
