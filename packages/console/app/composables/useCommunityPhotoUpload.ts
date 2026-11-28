import type { UploadingFile } from '@chronoframe/gallery/shared/types/uploading-file'
import type { AddPhotosToAlbumResult } from '@chronoframe/gallery/shared/utils/album'
import {
  UploadQueueStatus,
  UploadTransportStatus,
  isInFlightTransportStatus,
} from '@chronoframe/gallery/shared/utils/upload-status'
import { communitySessionHeaders } from '#gallery/composables/useEntryApi'
import { useUploadQueue } from './useUploadQueue'
import type { ConsolePhoto } from '../utils/communityReview'

/**
 * Community-edition owner uploads go directly to the Rust API as a single
 * authenticated request. Keep this transport independent from the Self-hosted
 * signed-url pipeline, and share it between the library and album picker.
 */
export function useCommunityPhotoUpload(concurrency = 6) {
  const consoleApi = useConsoleApi()
  const galleryPaths = useGalleryPaths()
  const queue = useUploadQueue(concurrency)
  const { uploadingFiles } = queue
  const submittedCommunityPhotos = new Map<string, string>()
  const { photos } = usePhotos()

  async function upload(
    file: File,
    fileId: string,
    albumId?: string,
    signal?: AbortSignal,
    onUploaded?: (photoId: string, fileId: string) => void,
  ) {
    const transport = useUpload({ timeout: 60_000 })
    const item: UploadingFile = {
      file,
      fileName: file.name,
      fileId,
      status: UploadQueueStatus.Uploading,
      canAbort: true,
      abortUpload: transport.abortUpload,
    }
    const update = () => {
      if (uploadingFiles.value.has(fileId))
        uploadingFiles.value = new Map(uploadingFiles.value).set(fileId, {
          ...item,
        })
    }
    uploadingFiles.value.set(fileId, item)
    update()
    let message = ''
    const abort = () => transport.abortUpload()
    signal?.addEventListener('abort', abort)
    try {
      signal?.throwIfAborted()
      const response = await transport.uploadFile(
        file,
        {
          mode: 'single',
          method: 'POST',
          url: galleryPaths.path(
            '/api/uploads?name=' + encodeURIComponent(file.name),
          ),
          headers: { ...communitySessionHeaders(), 'Idempotency-Key': fileId },
        },
        {
          onStatusChange(value) {
            if (value === UploadTransportStatus.Finalizing)
              item.status = UploadQueueStatus.Finalizing
            item.canAbort = isInFlightTransportStatus(value)
            update()
          },
          onProgress(progress) {
            item.progress = progress.percentage
            item.uploadProgress = progress
            update()
          },
          onError(_error, xhr) {
            if (xhr.status === 409 || xhr.status === 429) {
              try {
                if (
                  JSON.parse(xhr.responseText).error === 'photo_quota_exceeded'
                )
                  message = '已达到照片配额上限。'
              } catch {
                // Use the transport error for non-JSON failures.
              }
            }
          },
        },
      )
      const { id } = JSON.parse(response.responseText) as { id: string }
      submittedCommunityPhotos.set(fileId, id)
      onUploaded?.(id, fileId)
      item.status = UploadQueueStatus.Processing
      item.progress = 100
      if (albumId) {
        try {
          const result = await consoleApi<AddPhotosToAlbumResult>(
            '/api/albums/' + albumId + '/photos',
            {
              method: 'POST',
              body: { photoIds: [id] },
            },
          )
          if (result.missing) item.warning = '照片已上传，请在相册中重新添加。'
        } catch {
          item.warning = '照片已上传，请在相册中重新添加。'
        }
      }
    } catch (error) {
      item.status = UploadQueueStatus.Error
      item.error =
        message || (error instanceof Error ? error.message : String(error))
    } finally {
      signal?.removeEventListener('abort', abort)
      item.canAbort = false
      update()
    }
  }

  function enqueue(
    files: File[],
    albumId?: string,
    onUploaded?: (photoId: string, fileId: string) => void,
  ) {
    return queue.enqueue(files, (entry, signal) =>
      upload(entry.file, entry.fileId, albumId, signal, onUploaded),
    )
  }

  watch(photos, (items) => {
    if (!submittedCommunityPhotos.size) return
    const updated = new Map(uploadingFiles.value)
    const byId = new Map(
      items.map((photo) => [photo.id, photo as ConsolePhoto]),
    )
    for (const [fileId, photoId] of submittedCommunityPhotos) {
      const item = updated.get(fileId)
      const photo = byId.get(photoId)
      const review = photo?.community
      if (!item) {
        submittedCommunityPhotos.delete(fileId)
      } else if (
        review &&
        (review.imageState === 'failed' ||
          review.imageState === 'rejected' ||
          review.textState === 'rejected')
      ) {
        updated.set(fileId, {
          ...item,
          status: UploadQueueStatus.Error,
          error: review.reason || '图片或文字审核未通过。',
        })
        submittedCommunityPhotos.delete(fileId)
      } else if (photo?.originalUrl) {
        updated.set(fileId, { ...item, status: UploadQueueStatus.Completed })
        submittedCommunityPhotos.delete(fileId)
      }
    }
    uploadingFiles.value = updated
  })

  return {
    ...queue,
    uploadingFiles,
    upload,
    enqueue,
    submittedCommunityPhotos,
  }
}
