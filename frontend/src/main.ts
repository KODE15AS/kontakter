import { mount } from 'svelte'
import './stil.css'
import App from './App.svelte'

const mål = document.getElementById('app')
if (!mål) throw new Error('Fant ikke #app')

export default mount(App, { target: mål })
