// Feeds the same generated games to review_math.js and the Rust port and compares every number.
// Usage: CHESSJS=<path to chess.js 0.10.3> node test/compare_review.js <review_math.js>
const {Chess}=require(process.env.CHESSJS||'chess.js');global.Chess=Chess;
const RM=require(require('path').resolve(process.argv[2])),{execFileSync}=require('child_process');
let seed=1;const rnd=()=>(seed=(seed*48271)%2147483647)/2147483647,pick=a=>a[rnd()*a.length|0];
const uci=m=>m.from+m.to+(m.promotion||'');
const games=[];
for(let g=0;g<(+process.env.N||400);g++){
  const c=new Chess(),fens=[c.fen()],sans=[],ucis=[];
  for(let i=0,n=4+rnd()*90;i<n&&!c.game_over();i++){const all=c.moves({verbose:true}),caps=all.filter(m=>m.captured),m=c.move(pick(caps.length&&rnd()<.6?caps:all));sans.push(m.san);ucis.push(uci(m));fens.push(c.fen())}
  const positions=fens.map((f,i)=>{const b=new Chess(f),turn=f.split(' ')[1];
    if(b.game_over())return{turn,over:b.in_checkmate()?'mate':'draw',lines:[]};
    const line=()=>{const d=new Chess(f),pv=[];for(let k=0;k<6&&!d.game_over();k++){const all=d.moves({verbose:true}),caps=all.filter(m=>m.captured),m=d.move(pick(caps.length?caps:all));pv.push(uci(m))}return rnd()<.04?{cp:0,mate:pick([1,3,-2]),pv}:{cp:Math.round((rnd()-.5)*(rnd()<.5?80:1200)),mate:null,pv}};
    const lines=[line(),line()];if(ucis[i]&&rnd()<.5)lines[0].pv=[ucis[i]];return{turn,over:null,lines}});
  games.push({sans,ucis,fens,positions,book:sans.map((_,i)=>({eco:i<3&&rnd()<.5,rep:i<8&&rnd()<.3})),elo:{w:pick([null,400,900,1500,2200,3000]),b:pick([null,700,1200,2800])}})}
const rust=execFileSync('src-tauri/target/release/examples/classify',{input:games.map(g=>JSON.stringify(g)).join('\n')+'\n',maxBuffer:1<<28}).toString().trim().split('\n').map(JSON.parse);
let bad=0,moves=0;const seen={};
const same=(a,b)=>typeof a==='number'?typeof b==='number'&&Math.abs(a-b)<1e-9:a&&typeof a==='object'?b&&Object.keys(a).every(k=>k==='L'||k==='k'||same(a[k],b[k])):a===b;
games.forEach((g,i)=>{const js=RM.classify(g);js.moves.forEach((m,k)=>{const r=rust[i].moves[k];if(m.epLoss<1e-12&&r.epLoss<1e-12){r.std=m.std;r.cls=m.cls}});js.moves.forEach(m=>{moves++;seen[m.cls]=(seen[m.cls]||0)+1});if(!same(JSON.parse(JSON.stringify(js)),rust[i])){bad++;const j=JSON.parse(JSON.stringify(js));j.moves.forEach((m,k)=>{if(!same(m,rust[i].moves[k]))console.log("game",i,"ply",k,g.sans[k],"fen",g.fens[k],"reply",g.positions[k+1].lines[0]?.pv.join(" "),"\nJS",JSON.stringify(m),"\nRS",JSON.stringify(rust[i].moves[k]))});if(!same(j.accuracy,rust[i].accuracy))console.log("acc",j.accuracy,rust[i].accuracy)}});
console.log(games.length,'games,',moves,'moves,',bad,'mismatching games');console.log(seen);process.exit(bad?1:0);
