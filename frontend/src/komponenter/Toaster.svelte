<script lang="ts">
  import { app } from '../lib/app.svelte'
  import { melding } from '../lib/api'

  async function angre(id: number, f: () => Promise<void>) {
    app.lukk(id)
    try {
      await f()
      app.toast('Angret')
      app.endret()
    } catch (x) {
      app.toast(melding(x), 'feil')
    }
  }
</script>

<div class="toasts" aria-live="polite">
  {#each app.toasts as t (t.id)}
    <div class={`toast ${t.signal}`} role={t.signal === 'feil' ? 'alert' : 'status'}>
      <span class="tekst">{t.tekst}</span>
      {#if t.angre}
        <button type="button" onclick={() => angre(t.id, t.angre!)}>Angre</button>
      {/if}
      <button type="button" aria-label="Lukk melding" onclick={() => app.lukk(t.id)}>×</button>
    </div>
  {/each}
</div>
