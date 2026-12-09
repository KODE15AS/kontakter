import { defineConfig } from '@playwright/test'

// Kjøres av `bash prove.sh nettleser` i en container på kontakter-prove-nett.
export default defineConfig({
  testDir: './scenarioer',
  workers: 1,
  reporter: [['list']],
  outputDir: './test-results',
  globalSetup: './global-oppsett.ts',
  use: {
    baseURL: process.env.PROVE_URL ?? 'http://kontakter-prove:8000/',
    // Nettleseren går i UTC. Visningene setter tidssonen selv.
    locale: 'nb-NO',
    // Innloggingen gjøres én gang i det globale oppsettet.
    storageState: '/tmp/kontakter-innlogget.json',
  },
})
