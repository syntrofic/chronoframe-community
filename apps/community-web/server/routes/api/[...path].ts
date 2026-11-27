import {
  createError,
  defineEventHandler,
  getRequestURL,
  proxyRequest,
  setResponseHeader,
} from 'h3'
import { useRuntimeConfig } from 'nitropack/runtime'

export default defineEventHandler((event) => {
  const request = getRequestURL(event)
  const target = new URL(String(useRuntimeConfig(event).communityApiOrigin))
  target.pathname = request.pathname
  target.search = request.search
  if (!target.pathname.startsWith('/api/'))
    throw createError({ statusCode: 404 })
  setResponseHeader(event, 'cache-control', 'private, no-store')
  setResponseHeader(event, 'referrer-policy', 'no-referrer')
  return proxyRequest(event, target.toString(), {
    streamRequest: true,
    fetchOptions: { redirect: 'manual' },
  })
})
