import '@fontsource/philosopher/700.css'
import '@fontsource/poppins/700.css'
import '@fontsource/poppins/800.css'
import '@fontsource/poppins/900.css'
import '@fontsource/cabin/400.css'
import '@fontsource/cabin/400-italic.css'
import '@fontsource/cabin/500.css'
import '@fontsource/cabin/500-italic.css'
import '@fontsource/cabin/600.css'
import '@fontsource/cabin/600-italic.css'
import '@fontsource/cabin/700.css'
import '@fontsource/cabin/700-italic.css'

import './styles/tokens.css'
import './styles/app.css'

import { mount } from 'svelte'
import App from './App.svelte'

const target = document.getElementById('app')
if (!target) {
  throw new Error('Missing #app mount root')
}

mount(App, { target })
