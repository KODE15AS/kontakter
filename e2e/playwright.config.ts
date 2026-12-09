import { defineConfig } from '@playwright/test'

// Kjøres av `bash prove.sh nettleser` i en container på kontakter-prove-nett.
export default defineConfig({
  testDir: './scenarioer',
  workers: 1,
  reporter: [['list']],
  outputDir: './test-results',
  use: {
    baseURL: process.env.PROVE_URL ?? 'http://kontakter-prove:8000/',
    // Nettleseren går i UTC. Visningene setter tidssonen selv.
    locale: 'nb-NO',
  },
})
