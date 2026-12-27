<script lang="ts">
  // En innlogging med passkey, tegnet: Kontakter sender en utfordring,
  // enheten signerer den når personen låser opp, og Kontakter slipper
  // personen inn i tjenestene. Uten `animert` vises sluttbildet.
  // Fargene er bare profilens (--k15-*).
  let { animert = false }: { animert?: boolean } = $props()
</script>

<svg
  class="passkey"
  class:animert
  viewBox="0 0 560 220"
  role="img"
  aria-label="En telefon med fingeravtrykk signerer en utfordring fra Kontakter, som åpner tjenestene på kode15.app"
>
  <!-- Veien fram og tilbake mellom Kontakter og enheten. -->
  <path class="bane" d="M330 88 C 270 52, 210 52, 152 88" />
  <path class="bane" d="M152 132 C 210 168, 270 168, 330 132" />

  <!-- Enheten, med fingeravtrykket og den private nøkkelen. -->
  <rect class="enhet" x="42" y="26" width="108" height="168" rx="18" />
  <rect class="hakk" x="80" y="37" width="32" height="5" rx="2.5" />
  <g class="finger">
    <path d="M69 92 a29 29 0 0 1 54 0" />
    <path d="M74 110 v-10 a22 22 0 0 1 44 0 v6" />
    <path d="M81 116 v-16 a15 15 0 0 1 30 0 v12" />
    <path d="M88 118 v-18 a8 8 0 0 1 16 0 v18" />
    <path d="M96 100 v20" />
  </g>
  <g class="nokkel">
    <circle cx="80" cy="166" r="7" />
    <path d="M87 166 h27 M106 166 v7 M114 166 v6" />
  </g>

  <!-- Kontakter, med skjoldet som blir grønt når signaturen stemmer. -->
  <rect class="kontakter" x="330" y="50" width="120" height="120" rx="24" />
  <path class="skjold" d="M390 76 l28 10 v22 c0 19 -12 32 -28 38 c-16 -6 -28 -19 -28 -38 v-22 z" />
  <path class="sjekk" d="M377 110 l9 10 l17 -20" />

  <!-- Tjenestene under kode15.app. -->
  <path class="gren" d="M450 110 C 476 110, 474 45, 498 45" />
  <path class="gren" d="M450 110 H 498" />
  <path class="gren" d="M450 110 C 476 110, 474 175, 498 175" />
  <rect class="tjeneste" x="498" y="28" width="46" height="34" rx="8" />
  <rect class="tjeneste" x="498" y="93" width="46" height="34" rx="8" />
  <rect class="tjeneste" x="498" y="158" width="46" height="34" rx="8" />
  <circle class="lampe l1" cx="521" cy="45" r="6" />
  <circle class="lampe l2" cx="521" cy="110" r="6" />
  <circle class="lampe l3" cx="521" cy="175" r="6" />

  <!-- Det som reiser: utfordringen til enheten, og det signerte svaret tilbake. -->
  <circle class="utfordring" r="8" />
  <g class="svar">
    <circle r="10" />
    <path d="M-5 0 l4 4 l7 -8" />
  </g>
</svg>

<style>
  .passkey {
    display: block;
    width: 100%;
    height: auto;
  }
  path,
  circle,
  rect {
    fill: none;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .bane {
    stroke: var(--k15-blaagraa-lys);
    stroke-width: 2;
    stroke-dasharray: 3 7;
  }
  .enhet {
    fill: var(--k15-hvit);
    stroke: var(--k15-blaagraa-mork);
    stroke-width: 3;
  }
  .hakk {
    fill: var(--k15-linje);
  }
  .finger {
    stroke: var(--k15-beige);
    stroke-width: 3;
    transform-origin: 96px 104px;
  }
  .nokkel {
    stroke: var(--k15-skifer);
    stroke-width: 2.5;
  }
  .kontakter {
    fill: var(--k15-blaagraa-mork);
    /* Synlig når flisen fylles med samme farge ved hover. */
    stroke: var(--k15-hvit);
    stroke-width: 2;
  }
  .skjold {
    fill: var(--k15-signal-gronn);
    stroke: var(--k15-hvit);
    stroke-width: 3;
  }
  .sjekk {
    stroke: var(--k15-hvit);
    stroke-width: 4;
  }
  .gren {
    stroke: var(--k15-blaagraa-lys);
    stroke-width: 1.5;
  }
  .tjeneste {
    fill: var(--k15-hvit);
    stroke: var(--k15-blaagraa-lys);
    stroke-width: 2;
  }
  .lampe {
    fill: var(--k15-signal-gronn);
  }
  .utfordring {
    fill: var(--k15-beige);
    stroke: var(--k15-hvit);
    stroke-width: 2;
    offset-path: path('M330 88 C 270 52, 210 52, 152 88');
    offset-rotate: 0deg;
    opacity: 0;
  }
  .svar {
    offset-path: path('M152 132 C 210 168, 270 168, 330 132');
    offset-rotate: 0deg;
    opacity: 0;
  }
  .svar circle {
    fill: var(--k15-signal-gronn);
    stroke: var(--k15-hvit);
    stroke-width: 2;
  }
  .svar path {
    stroke: var(--k15-hvit);
    stroke-width: 2.5;
  }

  /* Én runde på sju sekunder: utfordringen ut, fingeren, svaret tilbake,
     og så åpner tjenestene seg én etter én. */
  .animert .utfordring {
    animation: utfordring 7s linear infinite;
  }
  .animert .finger {
    animation: finger 7s ease-in-out infinite;
  }
  .animert .svar {
    animation: svar 7s linear infinite;
  }
  .animert .skjold {
    animation: skjold 7s ease-in-out infinite;
  }
  .animert .lampe {
    animation: lampe 7s ease-in-out infinite;
  }
  .animert .l2 {
    animation-delay: 0.25s;
  }
  .animert .l3 {
    animation-delay: 0.5s;
  }

  @keyframes utfordring {
    0% {
      offset-distance: 0%;
      opacity: 0;
    }
    4% {
      opacity: 1;
    }
    24% {
      offset-distance: 100%;
      opacity: 1;
    }
    28%,
    100% {
      offset-distance: 100%;
      opacity: 0;
    }
  }
  @keyframes finger {
    0%,
    26% {
      stroke: var(--k15-beige);
      transform: scale(1);
    }
    34% {
      stroke: var(--k15-signal-gronn);
      transform: scale(1.12);
    }
    42%,
    90% {
      stroke: var(--k15-signal-gronn);
      transform: scale(1);
    }
    100% {
      stroke: var(--k15-beige);
      transform: scale(1);
    }
  }
  @keyframes svar {
    0%,
    40% {
      offset-distance: 0%;
      opacity: 0;
    }
    44% {
      offset-distance: 0%;
      opacity: 1;
    }
    64% {
      offset-distance: 100%;
      opacity: 1;
    }
    68%,
    100% {
      offset-distance: 100%;
      opacity: 0;
    }
  }
  @keyframes skjold {
    0%,
    64% {
      fill: var(--k15-blaagraa-mork);
    }
    70%,
    94% {
      fill: var(--k15-signal-gronn);
    }
    100% {
      fill: var(--k15-blaagraa-mork);
    }
  }
  @keyframes lampe {
    0%,
    70% {
      fill: var(--k15-linje);
    }
    76%,
    92% {
      fill: var(--k15-signal-gronn);
    }
    100% {
      fill: var(--k15-linje);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .animert .utfordring,
    .animert .finger,
    .animert .svar,
    .animert .skjold,
    .animert .lampe {
      animation: none;
    }
  }
</style>
