<script lang="ts">
  import PasskeyIllustrasjon from './PasskeyIllustrasjon.svelte'

  // Illustrasjonen med de tre stegene under. Brukes i boksen som vises når
  // pekeren står over flisen på «I dag», og i skuffen flisen åpner.
</script>

<div class="forklaring">
  <div class="bilde"><PasskeyIllustrasjon animert /></div>
  <ol class="steg">
    <li>
      <span class="k15-kicker">Steg 1</span>
      <strong>Kontakter sender en utfordring</strong>
      <p class="svak">Et nytt tall for hver innlogging. Det gjelder én gang, i fem minutter.</p>
    </li>
    <li>
      <span class="k15-kicker">Steg 2</span>
      <strong>Enheten din signerer</strong>
      <p class="svak">
        Du låser opp med fingeravtrykk, ansikt eller PIN. Den private nøkkelen forlater aldri enheten.
      </p>
    </li>
    <li>
      <span class="k15-kicker">Steg 3</span>
      <strong>Kontakter slipper deg inn</strong>
      <p class="svak">
        Kontakter har bare den offentlige nøkkelen, og sjekker signaturen. Innloggingen gjelder alle tjenestene på
        kode15.app.
      </p>
    </li>
  </ol>
</div>

<style>
  .bilde {
    max-width: 520px;
    margin: 0 auto 14px;
  }
  .steg {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 14px 20px;
  }
  .steg li {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .steg strong {
    color: var(--k15-tekst);
  }
  .steg p {
    margin: 0;
  }
</style>
