/* Game-review math: Expected Points (EP), move classification and CAPS2-style accuracy.
   Pure functions only. Engine scores are always handled from the SIDE TO MOVE's point of view
   (that is how Stockfish reports them) and converted to the mover's point of view explicitly below. */
(function(root){
'use strict';
const CFG={
  k:0.00368208,           // steepness of the cp -> EP curve at full strength (configurable)
  mateEP:0.999,           // forced mate for the side to move -> 0.999, against -> 0.001
  great:0.15,             // best move at least this much better than the 2nd best (never for mating moves)
  brilliant:{loss:0.02,before:0.85,after:0.45,sacrifice:2},
  miss:0.15,              // EP lost while the opponent's previous move was a Mistake/Blunder
  excellent:0.02,good:0.05,inaccuracy:0.10,mistake:0.20,   // upper EP-loss bounds; above mistake = blunder
  // Rating adjustment (a tunable approximation, NOT Chess.com's private calibration):
  //  - below eloHigh the EP curve gets flatter (k shrinks to kLow*k at eloLow), because engine evals predict results less sharply for weaker players
  //  - below lenientRef the Excellent/Good/Inaccuracy/Mistake bounds widen, up to lenientMax times
  rating:{on:true,def:1200,kLow:0.6,eloLow:600,eloHigh:2400,lenientRef:1800,lenientMax:1.3}
};
const VAL={p:1,n:3,b:3,r:5,q:9,k:0},clamp=(x,a,b)=>Math.min(b,Math.max(a,x)),avg=a=>a.reduce((x,y)=>x+y,0)/(a.length||1);

const cleanElo=v=>{v=parseInt(v,10);return v>=100&&v<=3500?v:null};
/* importer rating first, then the PGN header, then the default */
const resolveElo=(api,hdr)=>cleanElo(api)||cleanElo(hdr)||CFG.rating.def;
const kFor=elo=>{const r=CFG.rating;return r.on?CFG.k*clamp(r.kLow+(1-r.kLow)*(elo-r.eloLow)/(r.eloHigh-r.eloLow),r.kLow,1):CFG.k};
const lenFor=elo=>{const r=CFG.rating;return r.on?clamp(1+(r.lenientRef-elo)/4000,1,r.lenientMax):1};

/* EP in [0,1] for the side to move. score = {cp:Number} or {mate:Number} (mate>0: side to move mates). */
const ep=(s,k=CFG.k)=>s.mate!=null?(s.mate>0?CFG.mateEP:1-CFG.mateEP):1/(1+Math.exp(-k*s.cp));
const posEP=(p,k)=>p.over==='mate'?0:p.over==='draw'?0.5:ep(p.lines[0],k);   // EP for the side to move in that position

/* analyse(fen,depth) must resolve to [{cp,mate,pv:[uci...]}] (MultiPV order, side-to-move scores). */
async function buildPositions(fens,analyse,o={}){const out=[];
  for(let i=0;i<fens.length;i++){
    if(o.cancelled&&o.cancelled())throw 'cancel';if(o.progress)o.progress(i,fens.length);
    const c=new Chess(fens[i]),turn=fens[i].split(' ')[1];
    if(c.game_over()){out.push({turn,over:c.in_checkmate()?'mate':'draw',lines:[]});continue}
    let lines=await analyse(fens[i],o.depth);
    if(lines.length<Math.min(2,c.moves().length)){if(o.ensureMultiPV)o.ensureMultiPV();lines=await analyse(fens[i],o.depth)} // MultiPV 2 must be active
    out.push({turn,over:null,lines})}
  return out}

const mat=(fen,col)=>{let s=0;for(const row of new Chess(fen).board())for(const p of row)if(p)s+=(p.color===col?1:-1)*VAL[p.type];return s};
/* Material the mover really gives up: follow the engine line through the whole capture sequence until it goes quiet. */
function sacNet(fen0,fen1,pv,col){const b=new Chess(fen1);for(let k=0;k<Math.min(pv.length,8);k++){const u=pv[k],m=b.move({from:u.slice(0,2),to:u.slice(2,4),promotion:u[4]});if(!m||!m.captured)break}return mat(fen0,col)-mat(b.fen(),col)}
/* Static exchange evaluation on one square: material the side to move wins by starting captures there,
   both sides always capturing with their cheapest legal attacker and free to stop (legal moves only, so pins count). */
function see(fen,sq,depth=10){const c=new Chess(fen),w=p=>p==='k'?99:VAL[p];
  const caps=c.moves({verbose:true}).filter(m=>m.to===sq&&m.captured).sort((a,b)=>w(a.piece)-w(b.piece));
  if(!caps.length||depth===0)return 0;const m=caps[0];c.move(m);
  return Math.max(0,VAL[m.captured]-see(c.fen(),sq,depth-1))}
/* A real sacrifice: the engine's reply captures, the exchange there is lost for the mover on SEE,
   AND the material is still down once the whole capture sequence in the engine line has played out. */
function isSacrifice(fen0,fen1,pv,col){const first=pv[0];if(!first)return false;
  const b=new Chess(fen1),m=b.move({from:first.slice(0,2),to:first.slice(2,4),promotion:first[4]});if(!m||!m.captured)return false;
  const S=CFG.brilliant.sacrifice;return see(fen1,m.to)>=S&&sacNet(fen0,fen1,pv,col)>=S}

const stdClass=(loss,isBest,L=1)=>isBest||loss===0?'best':loss<=CFG.excellent*L?'excellent':loss<=CFG.good*L?'good':loss<=CFG.inaccuracy*L?'inaccuracy':loss<=CFG.mistake*L?'mistake':'blunder';
const moveScore=loss=>clamp(103.1668*Math.exp(-0.04354*(loss*100))-3.1669,0,100);

/* g = {sans,ucis,fens,positions,book:[{eco,rep}],elo:{w,b}}  ->  {moves:[...], accuracy:{w,b}, elo:{w,b}} */
function classify(g){
  const n=g.sans.length,P=g.positions,mv=[],E=g.elo||{},elo={w:resolveElo(E.w),b:resolveElo(E.b)};
  for(let i=0;i<n;i++){const mover=i%2?'b':'w',k=kFor(elo[mover]),L=lenFor(elo[mover]);
    // Stockfish flips its sign every ply: position i is scored for the mover, position i+1 for the opponent.
    if(P[i].turn!==mover||P[i+1].turn===mover)throw new Error('side-to-move mismatch at ply '+i);
    const l0=P[i].lines[0],best=l0?l0.pv[0]:null,isBest=!!best&&g.ucis[i]===best,
      epBefore=posEP(P[i],k),                // mover's EP before the move
      epAfter=1-posEP(P[i+1],k),             // opponent is to move after it, so flip to the mover's view
      epLoss=isBest?0:Math.max(0,epBefore-epAfter);
    mv.push({mover,k,L,epBefore,epAfter,epLoss,best,isBest,std:stdClass(epLoss,isBest,L)})}
  for(let i=0;i<n;i++){const m=mv[i],b=g.book[i]||{},l0=P[i].lines[0],l1=P[i].lines[1];
    const book=b.eco||(b.rep&&m.epLoss<=CFG.inaccuracy);          // repertoire-only lines must not be bad moves
    const finisher=P[i+1].over==='mate'||(l0&&l0.mate===1);        // checkmate / forced mate-in-1 stays Best, never Great
    const great=m.isBest&&!finisher&&l0&&l1&&ep(l0,m.k)-ep(l1,m.k)>=CFG.great;
    const B=CFG.brilliant;let brilliant=false;
    if(!book&&!great&&m.epLoss<=B.loss&&m.epBefore<B.before&&m.epAfter>=B.after&&!finisher)
      brilliant=isSacrifice(g.fens[i],g.fens[i+1],(P[i+1].lines[0]||{pv:[]}).pv,m.mover);
    const miss=i>0&&['mistake','blunder'].includes(mv[i-1].std)&&m.epLoss>=CFG.miss;
    m.cls=book?'book':great?'great':brilliant?'brilliant':miss?'miss':m.std;   // priority order
    m.score=moveScore(m.epLoss)}
  // accuracy: blend of a volatility-weighted mean and the plain mean (Lichess/CAPS2-style weights)
  const series=P.map(p=>{const e=posEP(p);return(p.turn==='w'?e:1-e)*100}),ws=clamp(Math.floor(n/10),2,8);
  const weight=i=>{const w=series.slice(i,i+ws),mu=avg(w);return clamp(Math.sqrt(avg(w.map(x=>(x-mu)**2))),0.5,12)};
  const acc={};for(const side of['w','b']){const idx=mv.map((m,i)=>m.mover===side?i:-1).filter(i=>i>=0),sc=idx.map(i=>mv[i].score),wt=idx.map(weight);
    const mean=avg(sc),weighted=idx.length?sc.reduce((s,x,j)=>s+x*wt[j],0)/wt.reduce((s,x)=>s+x,0):0;
    acc[side]=idx.length?{mean,weighted,blended:(mean+weighted)/2}:null}
  return{moves:mv,accuracy:acc,elo}}

const api={cfg:CFG,ep,posEP,kFor,lenFor,cleanElo,resolveElo,buildPositions,classify,sacNet,see,isSacrifice,moveScore,mat};
if(typeof module!=='undefined'&&module.exports)module.exports=api;else root.ReviewMath=api;
})(typeof window!=='undefined'?window:globalThis);
