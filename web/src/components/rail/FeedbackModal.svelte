<script lang="ts">
  import { t } from '../../lib/i18n'

  interface Props {
    onSubmit: (text: string) => Promise<void>
    onClose: () => void
  }

  let { onSubmit, onClose }: Props = $props()

  let text = $state('')
  let sending = $state(false)
  let err = $state<string | null>(null)
  let textareaEl = $state<HTMLTextAreaElement | null>(null)

  $effect(() => {
    textareaEl?.focus()
  })

  async function handleSubmit(): Promise<void> {
    if (!text.trim() || sending) return
    sending = true
    err = null
    try {
      await onSubmit(text.trim())
    } catch (e) {
      err = e instanceof Error ? e.message : t('feedback.sendFailed')
    } finally {
      sending = false
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="modal-backdrop"
  onclick={onClose}
  onkeydown={(e) => {
    if (e.key === 'Escape') onClose()
  }}
>
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div class="modal-card" role="dialog" aria-label={t('feedback.dialogAria')} tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <header class="modal-head">
      <span>{t('feedback.title')}</span>
      <button type="button" class="ghost tiny" onclick={onClose}>{t('ui.esc')}</button>
    </header>
    <textarea
      bind:this={textareaEl}
      class="report-text"
      rows="5"
      maxlength="4000"
      placeholder={t('feedback.placeholder')}
      bind:value={text}
      onkeydown={(e) => {
        if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') {
          e.preventDefault()
          void handleSubmit()
        }
      }}
    ></textarea>
    {#if err}
      <div class="modal-err">{err}</div>
    {/if}
    <div class="modal-actions">
      <button type="button" class="ghost" onclick={onClose}>{t('ui.cancel')}</button>
      <button
        type="button"
        class="primary"
        disabled={!text.trim() || sending}
        onclick={handleSubmit}
      >
        {sending ? t('feedback.sending') : t('feedback.sendReport')}
      </button>
    </div>
  </div>
</div>

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 100;
    background: rgba(10, 9, 10, 0.72);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .modal-card {
    width: 380px;
    background: var(--bg-rail);
    border: 1px solid var(--border-strong);
    border-radius: 4px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    box-shadow: 0 18px 48px rgba(0, 0, 0, 0.85);
  }

  .modal-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-weight: 700;
  }

  .tiny {
    padding: 2px 6px;
    font-size: 11px;
  }

  .report-text {
    width: 100%;
    resize: vertical;
    background: var(--bg-void);
    border: 1px solid var(--border-strong);
    border-radius: 3px;
    padding: 8px;
    color: var(--ink-primary);
  }

  .modal-err {
    color: var(--crimson-bright);
    font-size: 12px;
  }

  .modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
