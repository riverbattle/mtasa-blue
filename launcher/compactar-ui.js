// Roda no build (GitHub), antes de a interface ser embutida no .exe do launcher:
// embaralha o JavaScript (nomes trocados por letras, sem comentarios) e compacta CSS e HTML.
// Nao torna impossivel ler (nada que roda no PC do jogador e), mas tira o codigo legivel do executavel.
const fs = require('fs');
const path = require('path');
const { execSync } = require('child_process');
const pasta = path.join(__dirname, 'ui');
for (const f of fs.readdirSync(pasta)) {
  const c = path.join(pasta, f);
  if (f.endsWith('.js')) {
    execSync(`npx --yes terser "${c}" --compress --mangle --toplevel --comments false -o "${c}"`, { stdio: 'inherit' });
  } else if (f.endsWith('.css')) {
    let t = fs.readFileSync(c, 'utf8');
    t = t.replace(/\/\*[\s\S]*?\*\//g, '').replace(/\s*\n\s*/g, '').replace(/\s*([{};,>])\s*/g, '$1');
    fs.writeFileSync(c, t);
  } else if (f.endsWith('.html')) {
    let t = fs.readFileSync(c, 'utf8');
    t = t.replace(/<!--[\s\S]*?-->/g, '').replace(/\n\s*/g, '\n');
    fs.writeFileSync(c, t);
  }
}
console.log('Interface compactada e embaralhada.');
