<script lang="ts">
  import type { Merke } from '../lib/status'

  let { merke }: { merke: Merke } = $props()
</script>

<span class={`merke ${merke.signal}`}>{merke.tekst}</span>
