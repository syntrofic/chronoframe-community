import type { Photo } from '@chronoframe/contracts/resources'

export type TextReviewState = 'pending' | 'approved' | 'rejected'

export interface CommunityPhotoReview {
  draft: {
    title: string
    description: string
    tags?: string[]
    rating?: number | null
  } | null
  thumbnailPending: boolean
  imageState: string
  textState: TextReviewState
  reason?: string
}

export type ConsolePhoto = Photo & { community?: CommunityPhotoReview }

export function textReviewLabel(state: TextReviewState) {
  return { pending: '文字待审', approved: '文字通过', rejected: '文字驳回' }[
    state
  ]
}

export function reviewColor(state: string) {
  if (state === 'approved') return 'success'
  if (state === 'rejected' || state === 'failed') return 'error'
  return 'warning'
}

export function imageReviewLabel(state: string) {
  const labels: Record<string, string> = {
    queued: '待处理',
    converting: '转码中',
    pending_review: '图片待审',
    approved: '图片通过',
    rejected: '图片驳回',
    failed: '处理失败',
    deleting: '正在删除',
    submission_unknown: '等待核对',
  }
  return labels[state] || state
}
