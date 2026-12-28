// Asserts that the native app's opening lines and piece art are identical to the original's.
const fs=require('fs'),assert=require('assert');
const html=fs.readFileSync('reference/index.html','utf8');
const open='<script id="data">',start=html.indexOf(open)+open.length,DATA=new Function(html.slice(start,html.indexOf('</script>',start))+';return DATA')();
const want=Object.entries(DATA).flatMap(([o,a])=>a.map(([,,s])=>o+'|'+s.replace(/\{[^}]*\}/g,' ').trim().split(/\s+/).join(' '))).sort();
const have=fs.readFileSync('native/assets/lines.txt','utf8').trim().split('\n').map(l=>{const p=l.split('|');return p[0]+'|'+p[2]}).sort();
assert.deepStrictEqual(have,want,'opening lines differ');
let n=0;for(const [,p,d] of html.matchAll(/\.pc\[data-p=(\w\w)\]\{background-image:url\("data:image\/svg\+xml;base64,([^"]+)"/g)){
  assert(Buffer.from(d,'base64').equals(fs.readFileSync(`native/assets/${p}.svg`)),p+' art differs');n++}
assert.strictEqual(n,12);
console.log(`parity ok: ${want.length} lines, ${n} pieces`);
