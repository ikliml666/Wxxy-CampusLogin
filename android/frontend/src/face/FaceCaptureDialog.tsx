/**
 * 2D 人脸录入/验证共用弹窗（单例，挂在 App 根部，由 faceVerifyStore 命令式驱动）。
 * enroll：自动采帧（进度 x/N）；verify：随机动作挑战 + 本地比对。
 * 相机失败/用户取消/任何失败都以 reason 关闭，由验证门翻译成用户文案。
 *
 * 结构注意：Radix Dialog 的 Portal 内容挂载晚于外层组件的 effect——流程必须放在
 * DialogContent 内部的子组件（CaptureFlow）里跑，其自身 effect 时 video ref 必然就绪。
 */

import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Loader2, Camera, CheckCircle2 } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { useFaceDialogStore } from './faceVerifyStore'
import { openCamera, closeCamera, enrollFace, verifyFace, releaseFaceEngine, ensureFaceModels, type FaceChallenge } from './faceService'

const CHALLENGE_KEY: Record<FaceChallenge, string> = {
  blink: 'face.challengeBlink',
  turn: 'face.challengeTurn',
}

export function FaceCaptureDialog() {
  const { t } = useTranslation()
  const open = useFaceDialogStore((s) => s.open)
  const mode = useFaceDialogStore((s) => s.mode)
  const closeFaceDialog = useFaceDialogStore((s) => s.closeFaceDialog)

  return (
    <Dialog open={open} onOpenChange={(v) => { if (!v) closeFaceDialog({ ok: false, reason: 'cancel' }) }}>
      <DialogContent className="sm:max-w-[380px]">
        <DialogHeader>
          <DialogTitle>
            {mode === 'enroll' ? t('face.enrollTitle') : t('face.verifyTitle')}
          </DialogTitle>
        </DialogHeader>
        {open && <CaptureFlow mode={mode} onClose={closeFaceDialog} />}
      </DialogContent>
    </Dialog>
  )
}

function CaptureFlow({ mode, onClose }: { mode: 'enroll' | 'verify'; onClose: (r: { ok: boolean; reason?: string }) => void }) {
  const { t } = useTranslation()
  const videoRef = useRef<HTMLVideoElement>(null)
  const [phase, setPhase] = useState<'starting' | 'running' | 'success' | 'error'>('starting')
  const [facePresent, setFacePresent] = useState(true)
  const [progress, setProgress] = useState(0)
  const [challenge, setChallenge] = useState<FaceChallenge | null>(null)
  const [errorKey, setErrorKey] = useState<string>('')
  /** 人脸模型整体下载进度（0-100，null=不在下载）；模型不打包 APK（v2.4.0） */
  const [modelPercent, setModelPercent] = useState<number | null>(null)
  /** 重试计数：失败面板的重试按钮借此重跑整个流程 effect */
  const [attempt, setAttempt] = useState(0)

  useEffect(() => {
    let cancelled = false

    const run = async () => {
      try {
        // 首次启用人脸先取模型（共享 in-flight Promise；失败即刻报错，不开相机）
        await ensureFaceModels((p) => { if (!cancelled) setModelPercent(p) })
      } catch {
        if (!cancelled) {
          setPhase('error')
          setErrorKey('face.modelDownloadError')
        }
        return
      }
      if (cancelled) return
      setModelPercent(null)
      const video = videoRef.current
      if (!video) return
      try {
        await openCamera(video)
      } catch {
        if (!cancelled) {
          setPhase('error')
          setErrorKey('face.cameraError')
        }
        return
      }
      if (cancelled) return
      setPhase('running')
      if (mode === 'enroll') {
        const r = await enrollFace(video, (done) => setProgress(done), (p) => setFacePresent(p)).catch(() => null)
        if (cancelled) return
        if (r && r.ok) {
          setPhase('success')
          await new Promise((res) => setTimeout(res, 600))
          if (cancelled) return
        }
        onClose(r && r.ok ? { ok: true } : { ok: false, reason: r && 'reason' in r ? r.reason : 'timeout' })
      } else {
        const r = await verifyFace(
          video,
          (c) => setChallenge(c),
          (p) => setFacePresent(p),
        ).catch(() => null)
        if (cancelled) return
        if (r && r.ok) {
          setPhase('success')
          await new Promise((res) => setTimeout(res, 600))
          if (cancelled) return
        }
        onClose(r && r.ok ? { ok: true } : { ok: false, reason: r && 'reason' in r ? r.reason : 'mismatch' })
      }
    }
    void run()

    return () => {
      cancelled = true
      closeCamera(videoRef.current)
      // 弹窗关闭即释放引擎（卸载模型/权重），下次启用自动重建
      void releaseFaceEngine()
    }
  }, [mode, onClose, attempt])

  return (
    <div className="space-y-3">
      <div className="relative rounded-xl overflow-hidden bg-muted aspect-[3/4] max-h-[320px] mx-auto w-full">
        {/* 视频元素常驻（弹窗期间才播放），镜像显示模拟镜子 */}
        <video
          ref={videoRef}
          muted
          playsInline
          autoPlay
          className={phase === 'running' || phase === 'success' ? 'w-full h-full object-cover scale-x-[-1]' : 'invisible'}
        />
        {phase === 'starting' && (
          <div className="absolute inset-0 flex flex-col items-center justify-center gap-2 text-muted-foreground">
            <Loader2 className="h-6 w-6 animate-spin" />
            <p className="text-xs">
              {modelPercent !== null
                ? t('face.modelDownloading', { percent: modelPercent })
                : t('face.startingCamera')}
            </p>
          </div>
        )}
        {phase === 'success' && (
          <div className="absolute inset-0 flex flex-col items-center justify-center gap-2 bg-emerald-500/70 text-white">
            <CheckCircle2 className="h-8 w-8" />
            <p className="text-sm font-medium">{t('face.verifySuccess')}</p>
          </div>
        )}
        {phase === 'error' && (
          <div className="absolute inset-0 flex flex-col items-center justify-center gap-2 text-muted-foreground px-4 text-center">
            <Camera className="h-6 w-6" />
            <p className="text-xs">{t(errorKey || 'face.cameraError')}</p>
            <Button
              variant="outline"
              size="sm"
              className="mt-1"
              onClick={() => { setModelPercent(null); setErrorKey(''); setPhase('starting'); setAttempt((a) => a + 1) }}
            >
              {t('face.retry')}
            </Button>
          </div>
        )}
      </div>
      <div className="min-h-[48px] flex flex-col items-center justify-center gap-0.5 text-sm text-center">
        {mode === 'enroll' && phase === 'running' && (
          <>
            <span className="text-muted-foreground">
              {t('face.enrollProgress', { done: progress, total: 8 })}
            </span>
            {!facePresent && <span className="text-xs text-amber-700 dark:text-amber-400 dark:text-amber-400">{t('face.noFace')}</span>}
          </>
        )}
        {mode === 'verify' && phase === 'running' && challenge && (
          <>
            <span className="font-medium text-primary text-base">
              {t(CHALLENGE_KEY[challenge])}
            </span>
            {!facePresent && <span className="text-xs text-amber-700 dark:text-amber-400 dark:text-amber-400">{t('face.noFace')}</span>}
          </>
        )}
        {phase === 'starting' && <span className="text-xs text-muted-foreground">{t('face.pleaseHold')}</span>}
        {/* 安全性披露：2D 人脸非强安全校验，录入/验证两模式全程可见 */}
        <span className="text-[11px] text-muted-foreground">{t('face.securityNotice')}</span>
      </div>
      <Button
        variant="outline"
        className="w-full"
        onClick={() => onClose({ ok: false, reason: 'cancel' })}
      >
        {t('face.cancel')}
      </Button>
    </div>
  )
}
