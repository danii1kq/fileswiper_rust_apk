import { build } from 'esbuild'
import { execFileSync } from 'node:child_process'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

process.chdir(fileURLToPath(new URL('.',import.meta.url)))
mkdirSync('dist',{recursive:true})
execFileSync(process.execPath,['node_modules/@tailwindcss/cli/dist/index.mjs','-i','style.css','-o','dist/style.css','--minify'])
const js=await build({
  absWorkingDir:process.cwd(),entryPoints:['main.tsx'], bundle:true, format:'iife', minify:true,
  target:'chrome90', write:false, legalComments:'inline',
  define:{'process.env.NODE_ENV':'"production"'}
})
const font=(subset,range)=>`@font-face{font-family:Manrope;font-weight:200 800;font-display:swap;unicode-range:${range};src:url(data:font/woff2;base64,${readFileSync('node_modules/@fontsource-variable/manrope/files/manrope-'+subset+'-wght-normal.woff2').toString('base64')}) format("woff2")}`
const fonts=font("cyrillic","U+0400-045F,U+0490-0491,U+04B0-04B1,U+2116")+font("latin","U+0000-00FF,U+2000-206F,U+20AC,U+2122,U+2191,U+2193,U+2212")
const intro=readFileSync('intro.jpg').toString('base64')
const css=readFileSync('dist/style.css','utf8')
const notices=['KONSTA-LICENSE.txt','node_modules/lucide-react/LICENSE','node_modules/react/LICENSE','node_modules/react-dom/LICENSE','node_modules/@fontsource-variable/manrope/LICENSE']
  .map(file=>readFileSync(file,'utf8')).join('\n').replaceAll('--','- -')
const html=`<!doctype html><html lang="ru"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:; script-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<style>${fonts}${css}.intro-picture{background-image:url(data:image/jpeg;base64,${intro})}</style>
<!-- Third-party notices
${notices}
--></head><body><div id="root"></div><script>${js.outputFiles[0].text.replace(/<\/script/gi,'<\\/script')}</script></body></html>`
writeFileSync('dist/index.html',html)
writeFileSync('generated.ts','export default '+JSON.stringify(html)+';\n')
