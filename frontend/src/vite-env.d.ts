/// <reference types="vite/client" />

declare module '*.svelte' {
  import type { Component } from 'svelte'
  const komponent: Component<any>
  export default komponent
}
