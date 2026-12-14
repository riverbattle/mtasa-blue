const BORDAO = 'River Battle, seu novo Battle Royale';
const chamar = (cmd, dados) => window.__TAURI__.core.invoke(cmd, dados);
const el = id => document.getElementById(id);

const estado = {
  versao: '', cliente: null, pastaCliente: '', gta: null, logado: false,
  site: null, semSite: false, conta: null, jogando: false,
  entrando: null, abrindo: false, alerta: false, baixando: null,
  requerSenha: false, admin: false, manutencao: false, senhaSrv: '',
};

const tamanho = b => b >= 1073741824 ? (b / 1073741824).toFixed(1).replace('.', ',') + ' GB' : Math.max(1, Math.round(b / 1048576)) + ' MB';

const versaoMenor = (a, b) => {
  const x = String(a).split('.').map(Number), y = String(b).split('.').map(Number);
  for (let i = 0; i < 3; i++) { if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) < (y[i] || 0); }
  return false;
};

// Deixa os erros que vem do jogo em portugues e sem o prefixo tecnico.
function traduzirErro(texto) {
  const t = String(texto || '').trim();
  const b = t.toLowerCase();
  if (b.includes('incorrect password') || b.includes('senha incorreta')) return 'Senha do servidor incorreta';
  if (b.includes('currently full') || b.includes('cheio')) return 'O servidor está cheio, tente de novo';
  if (b.includes('launcher foi fechado')) return 'O launcher foi fechado, você saiu do servidor';
  if (b.includes('timed out')) return 'O servidor não respondeu a tempo';
  if (b.includes('connection') && b.includes('lost')) return 'A conexão com o servidor caiu';
  if (b.includes('banned')) return 'Você está banido do servidor';
  return t.replace(/^(disconnected|desconectado)\s*:\s*/i, '') || 'O jogo fechou com um erro';
}

function acao() {
  const s = estado.site;
  if (estado.atualizandoLauncher) return { texto: 'Atualizando', parado: true };
  if (s && s.versaoMinima && versaoMenor(estado.versao, s.versaoMinima)) return { texto: 'Atualizar o launcher', parado: false, fazer: () => chamar('abrir', { caminho: '/launcher' }), desatualizado: true };
  if (estado.entrando) return { texto: 'Aguardando', parado: true };
  if (!estado.logado && !(s && s.semRotas)) return { texto: 'Entrar com Discord', fazer: entrar };
  if (estado.baixando) {
    const b = estado.baixando;
    if (b.fase === 'instalando') return { texto: 'Instalando', parado: true };
    return { texto: 'Baixando ' + (b.total ? Math.floor(b.baixado / b.total * 100) : 0) + '%', parado: true };
  }
  if (estado.semSite) return { texto: 'Sem conexão', parado: true };
  if (!estado.cliente) return s && s.clienteVersao ? { texto: 'Baixar o jogo', fazer: baixar } : { texto: 'Em breve', parado: true };
  if (s && s.clienteVersao && s.clienteVersao !== estado.cliente) return { texto: 'Atualizar o jogo', fazer: baixar };
  if (estado.manutencao && !estado.admin) return { texto: 'Em manutenção', parado: true };
  if (estado.jogando) return { texto: 'Jogando', parado: true };
  if (estado.abrindo) return { texto: 'Abrindo', parado: true };
  return { texto: 'Jogar', fazer: jogar };
}

function confirmar(texto) {
  return new Promise(resolve => {
    const m = el('confirmar');
    el('confirmar-txt').textContent = texto;
    m.hidden = false;
    const fim = v => { m.hidden = true; el('confirmar-sim').onclick = null; el('confirmar-nao').onclick = null; resolve(v); };
    el('confirmar-sim').onclick = () => fim(true);
    el('confirmar-nao').onclick = () => fim(false);
  });
}

function aviso(texto, erro) {
  const a = el('aviso');
  a.hidden = !texto;
  a.classList.toggle('erro', !!erro);
  a.innerHTML = '';
  if (texto) a.append(...[].concat(texto));
}

function selo(id, texto, bom) {
  const b = el(id);
  b.textContent = texto;
  b.className = bom ? 'bom' : 'ruim';
}

let ultimaPresenca = '';
let abrindoTimer = null;
function avisarDiscord() {
  const s = estado.site;
  const detalhes = estado.jogando ? 'Jogando River Battle' : estado.baixando ? 'Baixando o jogo' : 'No launcher';
  const situacao = s && !s.semRotas && Number(s.online) > 0 ? Number(s.online).toLocaleString('pt-BR') + ' jogando agora' : 'Battle Royale em San Andreas';
  const chave = detalhes + '|' + situacao;
  if (chave === ultimaPresenca) return;
  ultimaPresenca = chave;
  chamar('presenca', { detalhes, situacao }).catch(() => {});
}

function pintar() {
  avisarDiscord();
  const a = acao();
  el('btn-texto').textContent = a.texto;
  el('btn-principal').disabled = !!a.parado;
  if (a.desatualizado) aviso('Seu launcher está desatualizado. Atualize para continuar jogando.', true);
  const bx = estado.baixando;
  el('lc-barra').hidden = !bx;
  if (bx) el('lc-barra').firstElementChild.style.width = (bx.fase === 'instalando' ? 100 : bx.total ? bx.baixado / bx.total * 100 : 0) + '%';

  const s = estado.site;
  el('online-n').textContent = s ? Number(s.online || 0).toLocaleString('pt-BR') : '0';
  el('online').classList.toggle('off', !s || estado.manutencao);
  el('lead').textContent = s && s.aviso ? s.aviso : '';
  const frase = (s && s.bordao) || BORDAO, corte = frase.indexOf(',');
  if (el('bordao').dataset.frase !== frase) {
    el('bordao').dataset.frase = frase; el('bordao').textContent = '';
    const a = document.createElement('span'); a.textContent = corte > 0 ? frase.slice(0, corte + 1) : frase;
    el('bordao').append(a);
    if (corte > 0) { const b = document.createElement('span'); b.className = 'rosa'; b.textContent = frase.slice(corte + 1).trim(); el('bordao').append(b); }
  }

  selo('st-servidor', estado.semSite ? 'Sem conexão' : !s ? '...' : estado.manutencao ? 'Manutenção' : 'Online', !!s && !estado.manutencao);
  const desatualizado = !!(estado.cliente && s && s.clienteVersao && s.clienteVersao !== estado.cliente);
  selo('st-jogo', estado.baixando ? 'Baixando' : !estado.cliente ? 'Não baixado' : desatualizado ? 'Atualizar' : 'Em dia', !!estado.cliente && !desatualizado && !estado.baixando);
  selo('st-gta', estado.gta ? 'Instalado' : 'Não achei', !!estado.gta);
  selo('st-protecao', !estado.logado ? 'Desligada' : estado.alerta ? 'Alerta' : 'Ativa', estado.logado && !estado.alerta);

  el('la-senha').hidden = !(estado.requerSenha && estado.logado && !estado.jogando && !estado.abrindo);
  // Sem internet o launcher fica bloqueado (menos se o jogo ja estiver aberto)
  el('offline').hidden = !(estado.semSite && !estado.jogando);
  el('btn-manut').hidden = !estado.admin;
  el('btn-manut').classList.toggle('on', estado.manutencao);
  el('btn-manut').title = estado.manutencao ? 'Tirar da manutenção' : 'Pôr em manutenção';

  const c = estado.conta;
  el('conta').hidden = !c;
  if (c) {
    el('conta-nome').textContent = c.nome;
    el('conta-id').textContent = 'ID ' + c.id;
    if (c.avatar && el('conta-foto').getAttribute('src') !== c.avatar) el('conta-foto').src = c.avatar;
  }
  el('cfg-jogo').textContent = estado.pastaCliente;
  if (document.activeElement !== el('cfg-endereco')) el('cfg-endereco').value = estado.enderecoTeste || '';
  el('cfg-gta').textContent = estado.gta || 'Não achei, o jogo pergunta a pasta na primeira vez';
  el('cfg-conta').textContent = c ? `${c.nome} (ID ${c.id})` : 'Nenhuma conta ligada';
  el('cfg-sair').hidden = !estado.logado;
  el('cfg-versao').textContent = 'Launcher ' + estado.versao + (estado.cliente ? ' · Jogo ' + estado.cliente : '');
}

async function buscarSite() {
  try {
    estado.site = await chamar('config_site');
    if (estado.site) { estado.requerSenha = !!estado.site.requerSenha; estado.manutencao = !!estado.site.manutencao; }
    estado.semSite = false;
  } catch (e) {
    estado.semSite = true;
  }
  pintar();
}

async function pulso() {
  ultimaPresenca = '';
  try {
    const erroJogo = await chamar('erro_do_jogo').catch(() => null);
    if (erroJogo) { estado.abrindo = false; aviso(traduzirErro(erroJogo), true); }
    if (estado.banido) return;
    const r = await chamar('pulso');
    if (mostrarBanido(r.banido)) return;
    if (r.deslogado) {
      estado.jogando = !!r.jogando;
      if (estado.logado) aviso(r.motivo && /banid/i.test(r.motivo) ? r.motivo : 'Sua sessão acabou, entre de novo com o Discord', true);
      estado.logado = false; estado.conta = null;
    } else {
      estado.semSite = false;
      estado.conta = r.conta || estado.conta;
      estado.jogando = !!r.jogando;
      if (estado.jogando) estado.abrindo = false;
      estado.alerta = !!r.alerta;
      if ('admin' in r) estado.admin = !!r.admin;
      if ('manutencao' in r) estado.manutencao = !!r.manutencao;
      if (estado.site && typeof r.online === 'number') estado.site.online = r.online;
      if (r.alerta) aviso('Feche os programas proibidos antes de jogar: ' + r.alerta, true);
      else if (el('aviso').classList.contains('erro')) aviso('');
    }
  } catch (e) {
    estado.semSite = true;
  }
  pintar();
}

// Tela de banido: decidida pelo site (PC, conta ou serial banidos). Cobre o launcher inteiro e para tudo:
// vigia, pulso e botao de jogar ficam sem efeito ate o launcher ser fechado.
function dataBan(ms) {
  if (!ms) return '';
  const d = new Date(ms), z = n => String(n).padStart(2, '0');
  return `${z(d.getDate())}/${z(d.getMonth() + 1)}/${d.getFullYear()} às ${z(d.getHours())}:${z(d.getMinutes())}`;
}
function mostrarBanido(b) {
  if (!b) return false;
  estado.banido = b;
  estado.entrando = null; estado.logado = false; estado.abrindo = false;
  el('ban-motivo').textContent = b.motivo || 'Trapaça detectada';
  el('ban-id').textContent = b.id ? '#' + b.id : '-';
  el('ban-tipo').textContent = b.tipo || 'Conta e computador';
  el('ban-desde').textContent = dataBan(b.desde) || '-';
  el('ban-ate').textContent = b.ate ? dataBan(b.ate) : 'Permanente';
  el('ban-sub').textContent = /computador/i.test(b.tipo || '') ? 'Esta conta e este computador não podem mais jogar o River Battle' : 'Esta conta não pode mais jogar o River Battle';
  el('ban-recorrer').onclick = () => chamar('abrir_link', { url: b.recurso || 'https://jogueriver.pro/#banido' }).catch(() => {});
  el('ban-fechar').onclick = () => chamar('fechar').catch(() => {});
  el('banido').hidden = false;
  chamar('presenca', { detalhes: 'River Battle', situacao: 'No launcher' }).catch(() => {});
  return true;
}

async function entrar() {
  try {
    const r = await chamar('entrar');
    if (mostrarBanido(r.banido)) return;
    const cod = document.createElement('b');
    cod.textContent = r.codigo;
    aviso(['Confirme no navegador que abriu. O código desta vez é ', cod]);
    estado.entrando = { segredo: r.segredo, ate: Date.now() + 10 * 60e3 };
    pintar();
    conferir();
  } catch (e) {
    aviso(String(e), true);
  }
}

async function conferir() {
  const t = estado.entrando;
  if (!t) return;
  if (Date.now() > t.ate) {
    estado.entrando = null;
    aviso('O tempo para confirmar acabou, tente de novo', true);
    return pintar();
  }
  try {
    const r = await chamar('conferir_entrada', { segredo: t.segredo });
    if (mostrarBanido(r.banido)) return;
    if (r.ok) {
      estado.entrando = null; estado.logado = true; estado.conta = r.conta || null;
      aviso('');
      pintar();
      return pulso();
    }
  } catch (e) {
    estado.entrando = null;
    aviso(String(e), true);
    return pintar();
  }
  setTimeout(conferir, 2500);
}

async function baixar() {
  const s = estado.site;
  estado.baixando = { fase: 'baixando', baixado: 0, total: (s && s.clienteTamanho) || 0 };
  aviso(s && s.clienteTamanho ? 'Baixando o River Battle, ' + tamanho(s.clienteTamanho) + '. Não feche o launcher' : 'Baixando o River Battle. Não feche o launcher');
  pintar();
  try {
    estado.cliente = await chamar('cliente_atualizar');
    aviso('');
  } catch (e) {
    aviso(String(e), true);
  }
  estado.baixando = null;
  pintar();
}

// Logs do launcher: cada evento vira um log em Components V2 no Discord (o site escreve).
function logar(tipo, detalhe) {
  return chamar('log_evento', { tipo, detalhe: detalhe ? String(detalhe) : null }).catch(() => {});
}

// Anticheat: varre e manda cada achado novo para o site como deteccao padronizada (categoria,
// severidade, confianca, modulo). O primeiro achado da varredura leva o print da tela. Achado forte
// fecha o jogo (estado BLOCKED); banimento e sempre decisao da equipe no painel.
async function anticheatVarrer() {
  if (!estado.acVistos) estado.acVistos = new Set();
  const achados = await chamar('anticheat_varrer').catch(() => []) || [];
  const novos = achados.filter(a => !estado.acVistos.has(a.texto));
  novos.forEach(a => estado.acVistos.add(a.texto));
  const fortes = achados.filter(a => a.forte);
  for (const [i, a] of novos.slice(0, 4).entries()) {
    const resp = await chamar('log_evento', {
      tipo: a.forte ? 'anticheat_pegou' : 'anticheat_suspeita',
      detalhe: a.texto,
      print: i === 0,
      deteccao: { categoria: a.categoria, severidade: a.severidade, confianca: a.confianca, modulo: a.modulo, bloqueou: !!a.forte },
    }).catch(() => null);
    if (resp && mostrarBanido(resp.banido)) return { forte: a.texto, banido: true };
  }
  return { forte: fortes.length ? fortes[0].texto : '' };
}

async function jogar() {
  if (estado.banido) return;
  estado.abrindo = true; pintar();
  try {
    await pulso();
    if (estado.alerta) return;
    if (estado.launcherAlterado) { aviso('Este River Launcher foi alterado. Baixe de novo em jogueriver.pro/launcher', true); estado.abrindo = false; pintar(); return; }
    // Anticheat antes de abrir: com trapaca aberta, o jogo nem abre
    const pre = await anticheatVarrer();
    if (pre.forte) { aviso('Feche isto para jogar: ' + pre.forte.replace(/^[^:]*:\s*/, ''), true); estado.abrindo = false; pintar(); return; }
    // A senha do servidor e so aqui no launcher; o jogo nunca pede
    if (estado.requerSenha) {
      if (!estado.senhaSrv) { aviso('Digite a senha do servidor', true); estado.abrindo = false; pintar(); return; }
      // true = certo ou nao deu pra conferir (deixa o jogo validar); false = o site disse que esta errada
      const ok = await chamar('conferir_senha', { senha: estado.senhaSrv }).catch(() => true);
      if (ok === false) { aviso('Senha incorreta', true); estado.abrindo = false; pintar(); return; }
    }
    await chamar('jogar', { endereco: estado.site && estado.site.endereco, senha: estado.requerSenha ? estado.senhaSrv : null });
    logar('jogo_aberto', estado.site && estado.site.endereco);
  } catch (e) {
    aviso(String(e), true);
    estado.abrindo = false;
  } finally {
    pintar();
    // Confere com frequencia enquanto o jogo abre; o botao fica em "Abrindo" ate o jogo entrar (ou desistir em 60s)
    let voltas = 0;
    clearInterval(abrindoTimer);
    abrindoTimer = setInterval(async () => {
      voltas++;
      await pulso();
      if (estado.jogando || !estado.abrindo || voltas >= 20) {
        clearInterval(abrindoTimer);
        estado.abrindo = false;
        pintar();
      }
    }, 3000);
  }
}

el('btn-principal').onclick = () => { const a = acao(); if (a.fazer) a.fazer(); };
el('btn-site').onclick = () => chamar('abrir', { caminho: '/' });
el('senha-srv').oninput = e => { estado.senhaSrv = e.target.value; };
el('btn-manut').onclick = async () => {
  const ligar = !estado.manutencao;
  if (ligar && !(await confirmar('Pôr o servidor em manutenção? Só a administração vai conseguir entrar.'))) return;
  try {
    const r = await chamar('manutencao', { ligar });
    estado.manutencao = !!(r && r.manutencao);
    aviso(estado.manutencao ? 'Servidor em manutenção. Só a administração entra.' : 'Manutenção desligada. O servidor voltou para todos.');
  } catch (e) { aviso(String(e), true); }
  pintar();
};
el('btn-min').onclick = () => chamar('minimizar');
el('btn-fechar').onclick = async () => {
  // Registra antes de sair (fechar o launcher derruba o jogo). Espera no maximo 2s pelo site.
  await Promise.race([logar('launcher_fechado', estado.jogando ? 'com o jogo aberto' : 'sem jogo aberto'), new Promise(r => setTimeout(r, 2000))]);
  chamar('fechar');
};
el('btn-config').onclick = el('conta').onclick = () => { el('painel').hidden = false; carregarConfig(); };
el('painel-fechar').onclick = () => { el('painel').hidden = true; };
el('painel').onclick = e => { if (e.target === el('painel')) el('painel').hidden = true; };
el('cfg-abrir').onclick = () => chamar('abrir_pasta').catch(() => {});
el('cfg-endereco-ok').onclick = async () => {
  try {
    estado.enderecoTeste = await chamar('definir_endereco', { endereco: el('cfg-endereco').value });
    el('painel').hidden = true;
    aviso(estado.enderecoTeste ? 'Modo de teste: o jogo vai entrar em ' + estado.enderecoTeste : '');
    pintar();
  } catch (e) { el('painel').hidden = true; aviso(String(e), true); }
};
window.__TAURI__.event.listen('launcher-atualizando', () => {
  estado.atualizandoLauncher = true;
  tirarCarregamento();
  aviso('Atualizando o launcher. Não feche, ele reabre sozinho');
  pintar();
});

window.__TAURI__.event.listen('cliente-progresso', e => {
  if (!estado.baixando) return;
  estado.baixando = e.payload;
  pintar();
});
el('cfg-sair').onclick = async () => {
  await chamar('sair_conta').catch(() => {});
  estado.logado = false; estado.conta = null; estado.alerta = false;
  el('painel').hidden = true;
  aviso('');
  pintar();
};
document.addEventListener('contextmenu', e => e.preventDefault());

// ---------- configurações do jogo ----------
const VOLUMES = ['mastervolume', 'sfxvolume', 'mtavolume', 'radiovolume', 'voicevolume'];
const pintarFaixa = f => {
  const p = (f.value - f.min) / (f.max - f.min) * 100;
  f.style.setProperty('--p', p + '%');
  const rotulo = f.closest('.campo').querySelector('label b');
  if (rotulo) rotulo.textContent = f.id === 'cj-fov' ? f.value : f.value + '%';
};
const dizerConfig = (texto, classe) => { el('cj-msg').textContent = texto; el('cj-msg').className = classe || ''; };

async function carregarConfig() {
  const c = await chamar('config_jogo_ler').catch(() => ({}));
  el('cj-nick').value = c.nick || '';
  el('cj-tela').value = c.display_windowed === '1' ? 'janela' : (c.display_fullscreen_style && c.display_fullscreen_style !== '0') ? 'borda' : 'cheia';
  const fps = c.fps_limit || '100';
  if (![...el('cj-fps').options].some(o => o.value === fps)) el('cj-fps').add(new Option(fps, fps));
  el('cj-fps').value = fps;
  el('cj-fov').value = c.fov || 70;
  for (const v of VOLUMES) el('cj-' + v).value = Math.round((c[v] === null || c[v] === undefined ? 1 : Number(c[v])) * 100);
  document.querySelectorAll('.campo input[type=range]').forEach(pintarFaixa);
  dizerConfig(estado.cliente ? 'As mudanças valem na próxima vez que o jogo abrir' : 'Baixe o jogo para poder configurar');
}

document.querySelectorAll('.campo input[type=range]').forEach(f => { f.oninput = () => pintarFaixa(f); });
document.querySelectorAll('.aba').forEach(a => {
  a.onclick = () => {
    document.querySelectorAll('.aba').forEach(x => x.classList.toggle('on', x === a));
    document.querySelectorAll('.pagina').forEach(p => { p.hidden = p.dataset.pagina !== a.dataset.aba; });
    el('cj-rodape').hidden = a.dataset.aba === 'launcher';
  };
});
el('cj-salvar').onclick = async () => {
  const tela = el('cj-tela').value;
  const valores = {
    fps_limit: el('cj-fps').value,
    fov: el('cj-fov').value,
    display_windowed: tela === 'janela' ? '1' : '0',
    display_fullscreen_style: tela === 'borda' ? '1' : '0',
  };
  if (el('cj-nick').value.trim()) valores.nick = el('cj-nick').value.trim();
  for (const v of VOLUMES) valores[v] = (el('cj-' + v).value / 100).toFixed(2);
  try {
    await chamar('config_jogo_gravar', { valores });
    dizerConfig('Salvo', 'bom');
  } catch (e) {
    dizerConfig(String(e), 'erro');
  }
};

el('inst-ok').onclick = async () => {
  el('inst-ok').disabled = true;
  el('inst-ok').textContent = 'Instalando';
  try {
    await chamar('instalar');
  } catch (e) {
    el('inst-msg').textContent = String(e);
    el('inst-msg').className = 'erro';
    el('inst-ok').disabled = false;
    el('inst-ok').textContent = 'Instalar';
  }
};

(async () => {
  const abriu = Date.now();
  const tirarCarregamento = () => setTimeout(() => el('loader').classList.add('fora'), Math.max(0, 1200 - (Date.now() - abriu)));
  Object.assign(estado, await chamar('estado_inicial'));
  // Aberto pelo "Desinstalar" do Windows: so mostra a tela de desinstalacao
  if (estado.desinstalar) {
    el('des-pasta').textContent = estado.pastaLauncher || '';
    el('desinstalar').hidden = false;
    pintar();
    tirarCarregamento();
    return;
  }
  if (estado.instalado === false) {
    el('inst-pasta').textContent = estado.pastaLauncher;
    el('instalar').hidden = false;
    pintar();
    tirarCarregamento();
    return;
  }
  pintar();
  // Versão nova do launcher publicada? Baixa, troca e reabre sozinho
  if (await chamar('launcher_atualizar').catch(() => false)) return;
  await buscarSite();
  tirarCarregamento();
  // So segue com internet: fica tentando a cada 5s, e o botao tenta na hora
  while (estado.semSite) {
    await new Promise(r => { const t = setTimeout(r, 5000); el('offline-tentar').onclick = () => { clearTimeout(t); r(); }; });
    await buscarSite();
  }
  // PC banido ve a tela de banido antes de qualquer login
  const sit = await chamar('situacao_pc').catch(() => null);
  if (sit && mostrarBanido(sit.banido)) return;
  await pulso();
  if (estado.banido) return;
  logar('launcher_aberto');
  // O proprio launcher confere se o .exe e o publicado; alterado nao abre o jogo
  chamar('launcher_conferir').then(motivo => {
    if (!motivo) return;
    estado.launcherAlterado = true;
    chamar('log_evento', { tipo: 'launcher_alterado', detalhe: motivo, print: false, deteccao: { categoria: 'integridade', severidade: 'CRITICAL', confianca: 90, modulo: 'launcher', bloqueou: true } }).catch(() => {});
  }).catch(() => {});
  setInterval(pulso, 30000);
  setInterval(buscarSite, 120000);
  // Vigia local rapido: enquanto esta jogando, confere o jogo a cada 2s pelo mutex.
  // Assim, quando o jogador fecha o jogo, o launcher volta na hora em vez de esperar
  // o proximo pulso do servidor (ate 30s).
  // Vigia de 2s: pega na hora o erro que o jogo deixou (senha errada, desconectado, expulso...)
  // e percebe quando o jogo fechou, sem esperar o pulso de 30s.
  let ultimaVarredura = 0;
  const fimDeJogo = motivo => {
    if (estado.acLogado) logar('jogo_fechado', motivo);
    estado.acLogado = false; estado.acVistos = new Set(); estado.acVarrendo = false;
    estado.jogando = false; estado.abrindo = false;
    pintar();
  };
  setInterval(async () => {
    if (!estado.jogando && !estado.abrindo) return;
    const erroJogo = await chamar('erro_do_jogo').catch(() => null);
    if (erroJogo) {
      const msg = traduzirErro(erroJogo);
      aviso(msg, true);
      if (!estado.acLogado) logar('jogo_fechado', msg);
      fimDeJogo(msg);
      return;
    }
    if (!estado.jogando) return;
    // Jogo confirmado aberto: o anticheat do launcher passa a vigiar (loga uma vez por sessao).
    if (!estado.acLogado) { estado.acLogado = true; logar('anticheat_ativo'); }
    const aberto = await chamar('jogo_esta_aberto').catch(() => true);
    if (!aberto) { fimDeJogo('fechou normalmente'); return; }
    // Varredura do anticheat a cada 8s (a primeira logo que o jogo abre).
    if (Date.now() - ultimaVarredura >= 8000 && !estado.acVarrendo) {
      ultimaVarredura = Date.now();
      estado.acVarrendo = true;
      try {
        const r = await anticheatVarrer();
        if (r.forte) {
          await chamar('anticheat_derrubar').catch(() => {});
          aviso('O anticheat fechou o jogo: ' + r.forte, true);
          fimDeJogo('anticheat: ' + r.forte);
        }
      } finally { estado.acVarrendo = false; }
    }
  }, 2000);
})();

el('offline-tentar').onclick = () => buscarSite();

el('des-cancelar').onclick = () => chamar('fechar');
el('des-ok').onclick = async () => {
  el('des-ok').disabled = true; el('des-cancelar').disabled = true;
  el('des-ok').textContent = 'Desinstalando';
  el('des-msg').classList.remove('erro');
  el('des-msg').textContent = 'Removendo o River Battle, o launcher fecha sozinho';
  try {
    await chamar('desinstalar', { tudo: el('des-tudo').checked });
  } catch (e) {
    el('des-msg').textContent = String(e); el('des-msg').classList.add('erro');
    el('des-ok').disabled = false; el('des-cancelar').disabled = false; el('des-ok').textContent = 'Desinstalar';
  }
};
