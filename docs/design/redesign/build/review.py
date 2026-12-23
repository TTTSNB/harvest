from ui import *
import data as D
SHORT={'history':None,'related':'Related company','holder':'Bought by R. Vale','check':'No payee shown','mixed':'Mixed use in 2024','fuel':'May duplicate mileage','personal':'Looks personal','new':'New merchant','orders':'Orders not itemized','receipt':'Receipt without a charge'}
LONG={'related':'Alder Property LLC is one of your own companies. Payments between your companies are never filed automatically. Say whether this is rent you pay, or money moved between your own accounts.',
'holder':'Bought by R. Vale, the second cardholder on Business card 7723. A cardholder\u2019s purchases are not filed automatically until you have confirmed their history.',
'check':'The bank statement gives only the check number and the amount. Enter who the check was written to, then choose a category.',
'mixed':'In 2024 you filed Bigbox Warehouse as business 3 times and as personal 5 times. Untick the personal purchases, or split a bill between business and personal.',
'fuel':'Fuel is normally covered by the mileage figure. Filing it as an expense as well would count it twice.',
'personal':'Looks like personal spending. It is never filed as a business expense without your answer.',
'new':'No history with this merchant in 2023 or 2024.',
'orders':'The card statement does not say what was ordered. Add your Marketplace order history file and each order will be named.',
'receipt':'Receipt photo with no matching card or bank charge near Jul 19. It counts only if you confirm it was paid in cash or from an account that has no statements here.'}
G=[]
for k,L in D.GROUPS.items():
    t0=L[0]; why=t0['why']
    G.append(dict(k=k,name=t0['who'],sub='',why=why,sug=t0['sug'],
      short=SHORT[why] or f"Filed {t0.get('hist')} times in 2024",
      long=LONG.get(why) or f"You filed {t0['who']} under {t0['sug']} {t0.get('hist')} times in 2024, and never under anything else.",
      tx=[dict(id=t['id'],m=t['m'],d=t['d'],a=t['a'],acc=t['acc'],item=t.get('item','')) for t in L]))
STM={}
for t in D.T: STM.setdefault(f"{t['acc']}-{t['m']}",[]).append([t['id'],t['d'],t['who'].upper(),t['a'],1 if t['kind']=='income' else 0])
used={f"{t['acc']}-{t['m']}" for g in G for t in g['tx']}
STM={k:v for k,v in STM.items() if k in used}
absall=sum(abs(t['a']) for t in D.EX); absfiled=sum(abs(t['a']) for t in D.FILED)
content=tpl('''<div style="padding: 16px 20px 0; display: flex; flex-direction: column; gap: 12px; flex: 1 1 auto; min-height: 0">
<header style="display: flex; align-items: flex-end; justify-content: space-between; gap: 24px"><div style="min-width: 0"><h1 style="margin: 0; font-size: 20px; line-height: 26px; font-weight: 700; letter-spacing: -0.01em">Needs review</h1><p style="margin: 2px 0 0; font-size: 13px; line-height: 19px; color: $T2$">Transactions that could not be filed automatically. Nothing here is counted in any total until you answer.</p></div>
<div style="flex: none; width: 250px"><div style="display: flex; justify-content: space-between; font-size: 12px; color: $T2$"><span style="font-weight: 600">Expense amount filed</span><span style="font-weight: 700; color: $INK$">{{ pct }}%</span></div><div role="img" aria-label="Share of expense amount filed" style="height: 6px; background: #DDE2E9; margin-top: 5px"><div style="height: 6px; background: $ACC$; width: {{ pctw }}"></div></div><div style="font-size: 12px; color: $T3$; margin-top: 4px">{{ left }}</div></div></header>
<sc-if value="{{ canStop }}" hint-placeholder-val="{{ false }}"><div role="status" style="display: flex; align-items: center; gap: 10px; padding: 8px 12px; background: $OKBG$; border: 1px solid #B9D8C6; border-radius: 4px; color: $OK$"><span style="font-weight: 700">90% of the year&#39;s expense amount is filed.</span><span style="color: $INK$">You can stop here. Transactions still in review go on a separate &quot;Not filed&quot; sheet in the export.</span><a href="Export.dc.html" style="margin-left: auto; font-weight: 600">Open Export for accountant</a></div></sc-if>
<div style="display: flex; gap: 12px; flex: 1 1 auto; min-height: 0; padding-bottom: 14px">
<section aria-label="Review queue" style="$PANELS$; flex: 1 1 auto; min-width: 0; display: flex; flex-direction: column">
<div style="display: flex; align-items: center; gap: 8px; padding: 8px 10px; border-bottom: 1px solid $LINE$">
<div role="group" aria-label="Show" style="display: flex">
<sc-for list="{{ filters }}" as="f" hint-placeholder-count="4"><button type="button" onClick="{{ f.pick }}" aria-pressed="{{ f.on }}" style="height: 28px; padding: 0 10px; margin-right: -1px; border: 1px solid $LINE2$; font-size: 13px; cursor: pointer; white-space: nowrap; background: {{ f.bg }}; color: {{ f.fg }}; font-weight: {{ f.fw }}">{{ f.label }} <span style="font-weight: 600; opacity: 0.8">{{ f.n }}</span></button></sc-for>
</div>
<div style="position: relative; margin-left: auto; width: 200px"><span style="position: absolute; left: 8px; top: 6px; color: $T3$; display: flex">$IS$</span><input type="search" aria-label="Filter by merchant" placeholder="Filter by merchant" value="{{ q }}" onChange="{{ setQ }}" style="$FIELD$; height: 28px; width: 100%; padding-left: 30px"></div>
</div>
<sc-if value="{{ showQueue }}" hint-placeholder-val="{{ true }}">
<div style="display: flex; align-items: center; gap: 8px; padding: 7px 10px; border-bottom: 1px solid $LINE$; background: #F7F8FA">
<span style="font-weight: 600; white-space: nowrap">{{ selText }}</span>
<span style="margin-left: auto; display: flex; gap: 8px">
<button type="button" onClick="{{ bulkAccept }}" disabled="{{ noSug }}" style="$B1$; height: 28px; opacity: {{ sugOp }}">$ICK$ {{ acceptLabel }}</button>
<button type="button" onClick="{{ bulkPersonal }}" disabled="{{ noSel }}" style="$B2$; height: 28px; opacity: {{ selOp }}">Mark personal</button>
<button type="button" onClick="{{ bulkLater }}" disabled="{{ noSel }}" style="$B2$; height: 28px; opacity: {{ selOp }}">Decide later</button>
</span></div>
<div style="flex: 1 1 auto; min-height: 0; overflow: auto">
<table class="t rows stick" style="width: 100%; table-layout: fixed">
<thead><tr>
<th scope="col" style="width: 4%; $TH$; padding: 7px 0 7px 10px"><input type="checkbox" aria-label="Select all rows shown" checked="{{ allSel }}" onChange="{{ toggleAll }}" style="$CHK$"></th>
<th scope="col" style="width: 24.5%; $TH$"><button type="button" onClick="{{ sortName }}" style="$THB$">Merchant or payee {{ arName }}</button></th>
<th scope="col" style="width: 5.5%; $TH$; text-align: right"><button type="button" onClick="{{ sortN }}" style="$THB$">Txns {{ arN }}</button></th>
<th scope="col" style="width: 11%; $TH$; text-align: right"><button type="button" onClick="{{ sortAmt }}" style="$THB$">Amount {{ arAmt }}</button></th>
<th scope="col" style="width: 17%; $TH$">Status</th>
<th scope="col" style="width: 17%; $TH$">Proposed category</th>
<th scope="col" style="width: 21%; $TH$">Why it is here</th>
</tr></thead>
<tbody>
<sc-for list="{{ rows }}" as="r" hint-placeholder-count="14">
<tr onClick="{{ r.open }}" aria-selected="{{ r.cur }}" style="background-color: {{ r.bg }}">
<td onClick="{{ r.stop }}" style="$TD$; padding: 5px 0 5px 10px; box-shadow: inset 3px 0 0 {{ r.bar }}"><input type="checkbox" aria-label="{{ r.aria }}" checked="{{ r.sel }}" onChange="{{ r.toggle }}" style="$CHK$"></td>
<th scope="row" style="$TD$; text-align: left; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">{{ r.name }} <span style="font-weight: 400; color: $T3$">{{ r.sub }}</span></th>
<td style="$TD$; text-align: right">{{ r.n }}</td>
<td style="$TD$; text-align: right; font-weight: 600">{{ r.amt }}</td>
<td style="$TD$"><span style="display: inline-block; padding: 0 7px; border-radius: 3px; font-size: 12px; line-height: 20px; font-weight: 600; white-space: nowrap; color: {{ r.tc }}; background: {{ r.tb }}">{{ r.status }}</span></td>
<td style="$TD$; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; color: {{ r.cc }}">{{ r.cat }}</td>
<td style="$TD$; color: $T2$; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">{{ r.short }}</td>
</tr>
</sc-for>
</tbody>
<tfoot><tr><td style="$TF$"><br></td><td style="$TF$">{{ footLabel }}</td><td style="$TF$; text-align: right">{{ footN }}</td><td style="$TF$; text-align: right">{{ footAmt }}</td><td style="$TF$"><br></td><td style="$TF$"><br></td><td style="$TF$"><br></td></tr></tfoot>
</table>
<sc-if value="{{ empty }}" hint-placeholder-val="{{ false }}"><div style="padding: 28px 16px; text-align: center; color: $T2$"><div style="font-weight: 700; color: $INK$">{{ emptyTitle }}</div><div>{{ emptyText }}</div></div></sc-if>
</div>
</sc-if>
<sc-if value="{{ showDone }}" hint-placeholder-val="{{ false }}">
<div style="flex: 1 1 auto; min-height: 0; overflow: auto">
<sc-for list="{{ log }}" as="e" hint-placeholder-count="2"><div style="display: flex; align-items: center; gap: 12px; padding: 8px 12px; border-bottom: 1px solid $LINE$"><span style="color: $OK$; display: flex">$ICK$</span><div style="flex: 1 1 auto; min-width: 0"><div style="font-weight: 600">{{ e.label }}</div><div style="$SUB$">{{ e.detail }}</div></div><button type="button" onClick="{{ e.undo }}" style="$B2$; height: 28px">Undo</button></div></sc-for>
<sc-if value="{{ noLog }}" hint-placeholder-val="{{ false }}"><div style="padding: 28px 16px; text-align: center; color: $T2$"><div style="font-weight: 700; color: $INK$">Nothing filed in this session yet</div><div>Each answer you give is listed here and can be undone on its own.</div></div></sc-if>
</div>
</sc-if>
<sc-if value="{{ hasToast }}" hint-placeholder-val="{{ false }}"><div role="status" style="display: flex; align-items: center; gap: 10px; padding: 7px 10px; border-top: 1px solid $LINE2$; background: $INK$; color: #FFFFFF; border-radius: 0 0 3px 3px"><span style="display: flex">$ICK$</span><span style="flex: 1 1 auto; min-width: 0">{{ toast }}</span><button type="button" onClick="{{ undoLast }}" style="$BTN$; height: 26px; background: transparent; color: #FFFFFF; border: 1px solid #8A95A5">Undo</button><button type="button" aria-label="Dismiss" onClick="{{ hideToast }}" style="$BTN$; height: 26px; padding: 0 5px; background: transparent; color: #FFFFFF; border: 1px solid transparent">$IX$</button></div></sc-if>
</section>

<aside aria-label="Details" style="$PANELS$; flex: none; width: 432px; display: flex; flex-direction: column; min-height: 0">
<sc-if value="{{ hasPane }}" hint-placeholder-val="{{ true }}">
<div style="padding: 10px 14px; border-bottom: 1px solid $LINE$"><div style="font-size: 11px; font-weight: 700; letter-spacing: 0.07em; color: $T3$">DETAILS</div><div style="display: flex; align-items: baseline; justify-content: space-between; gap: 10px"><h2 style="margin: 0; font-size: 16px; line-height: 22px; font-weight: 700; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">{{ p.name }}</h2><span style="font-size: 16px; font-weight: 700; flex: none">{{ p.amt }}</span></div><div style="$SUB$">{{ p.meta }}</div></div>
<div style="flex: 1 1 auto; min-height: 0; overflow: auto; display: flex; flex-direction: column">
<div style="padding: 10px 14px; border-bottom: 1px solid $LINE$; display: flex; flex-direction: column; gap: 4px"><div style="$LABEL$">Why it is here</div><div style="line-height: 19px">{{ p.long }}</div>
<sc-if value="{{ p.isOrders }}" hint-placeholder-val="{{ false }}"><div><button type="button" onClick="{{ addOrders }}" style="$B2$; height: 28px; margin-top: 4px">$IPLUS$ Add order history file</button></div></sc-if>
</div>
<div style="padding: 10px 14px; border-bottom: 1px solid $LINE$; display: flex; flex-direction: column; gap: 8px">
<sc-if value="{{ p.isCheck }}" hint-placeholder-val="{{ false }}"><div style="display: flex; flex-direction: column; gap: 3px"><label for="payee" style="$LABEL$">Check written to</label><input id="payee" type="text" autocomplete="off" value="{{ payee }}" onChange="{{ setPayee }}" placeholder="Name of person or company" style="$FIELD$"></div></sc-if>
<sc-if value="{{ p.isReceipt }}" hint-placeholder-val="{{ false }}"><div style="display: flex; flex-direction: column; gap: 3px"><label for="paid" style="$LABEL$">How it was paid</label><select id="paid" value="{{ paid }}" onChange="{{ setPaid }}" style="$FIELD$"><option value="">Choose one</option><option value="cash">Cash</option><option value="nostmt">An account with no statements here</option><option value="wait">A card whose statement has not arrived yet</option></select></div></sc-if>
<div style="display: flex; flex-direction: column; gap: 3px"><label for="cat" style="$LABEL$">File under</label>
<select id="cat" value="{{ p.cat }}" onChange="{{ setCat }}" style="$FIELD$"><option value="">Choose a category</option><sc-for list="{{ p.opts }}" as="o" hint-placeholder-count="10"><option value="{{ o.v }}">{{ o.l }}</option></sc-for></select></div>
<sc-if value="{{ p.canAlways }}" hint-placeholder-val="{{ true }}"><label style="display: flex; align-items: center; gap: 7px; color: $T2$"><input type="checkbox" checked="{{ p.always }}" onChange="{{ toggleAlways }}" style="$CHK$">{{ p.alwaysText }}</label></sc-if>
<sc-if value="{{ hasErr }}" hint-placeholder-val="{{ false }}"><div role="alert" style="color: $BAD$; font-weight: 600">{{ err }}</div></sc-if>
<div style="display: flex; gap: 8px; flex-wrap: wrap"><button type="button" onClick="{{ fileCur }}" style="$B1$">{{ p.fileLabel }}</button><button type="button" onClick="{{ personalCur }}" style="$B2$">Personal</button><button type="button" onClick="{{ openSplit }}" style="$B2$">Split</button><button type="button" onClick="{{ laterCur }}" style="$B3$">Decide later</button></div>
</div>
<div style="padding: 10px 14px 12px; border-bottom: 1px solid $LINE$; display: flex; flex-direction: column; gap: 6px"><div style="display: flex; justify-content: space-between; align-items: baseline; gap: 8px"><span style="$LABEL$">Source document</span><a href="Detail.dc.html" style="font-size: 12px; font-weight: 600">Open source page</a></div>
<div style="border: 1px solid $LINE2$; background: #FBFBF9; padding: 8px 10px; font-family: $MONO$; font-size: 11.5px; line-height: 17px"><div style="display: flex; justify-content: space-between; gap: 8px; padding-bottom: 5px; margin-bottom: 4px; border-bottom: 1px solid $INK$; font-weight: 600"><span>{{ src.title }}</span><span>{{ src.page }}</span></div>
<sc-for list="{{ src.lines }}" as="l" hint-placeholder-count="5"><div style="display: flex; gap: 10px; padding: 1px 4px; background: {{ l.bg }}; font-weight: {{ l.fw }}"><span style="width: 46px; flex: none">{{ l.date }}</span><span style="flex: 1 1 auto; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">{{ l.who }}</span><span>{{ l.amt }}</span></div></sc-for>
</div><div style="$SUB$">{{ src.note }}</div></div>
<div style="padding: 10px 0 0"><div style="$LABEL$; padding: 0 14px 6px">{{ p.txTitle }}</div>
<table class="t rows" style="width: 100%; table-layout: fixed"><thead><tr><th scope="col" style="width: 10%; $TH$; padding: 5px 0 5px 14px"><span style="position: absolute; width: 1px; height: 1px; overflow: hidden">Include</span><br></th><th scope="col" style="width: 20%; $TH$; padding: 5px 8px">Date</th><th scope="col" style="width: 44%; $TH$; padding: 5px 8px">Account</th><th scope="col" style="width: 26%; $TH$; padding: 5px 14px 5px 8px; text-align: right">Amount</th></tr></thead><tbody>
<sc-for list="{{ p.tx }}" as="t" hint-placeholder-count="4"><tr onClick="{{ t.show }}" style="background-color: {{ t.bg }}"><td onClick="{{ t.stop }}" style="$TD$; padding: 4px 0 4px 14px"><input type="checkbox" aria-label="{{ t.aria }}" checked="{{ t.on }}" onChange="{{ t.toggle }}" style="$CHK$"></td><td style="$TD$; padding: 4px 8px; white-space: nowrap">{{ t.date }}</td><td style="$TD$; padding: 4px 8px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">{{ t.acc }}</td><td style="$TD$; padding: 4px 14px 4px 8px; text-align: right">{{ t.amt }}</td></tr></sc-for>
</tbody></table></div>
</div>
</sc-if>
<sc-if value="{{ noPane }}" hint-placeholder-val="{{ false }}"><div style="padding: 28px 18px; color: $T2$"><div style="font-weight: 700; color: $INK$">No row selected</div><div>Select a row to see why it is in review, its transactions and the statement lines they were read from.</div></div></sc-if>
</aside>
</div>
</div>''',IS=ic('search',16),ICK=ic('check',15),IX=ic('x',14),IPLUS=ic('plus',14),THB=f'all: unset; cursor: pointer; font-weight: 600; color: {T2}; white-space: nowrap')
overlay=tpl('''<sc-if value="{{ splitOpen }}" hint-placeholder-val="{{ false }}"><div style="$OVER$"><div role="dialog" aria-modal="true" aria-label="Split between business and personal" style="$DLG$">
<div><h2 style="margin: 0; font-size: 16px; line-height: 22px; font-weight: 700">Split between business and personal</h2><div style="$SUB$">{{ sp.what }}</div></div>
<div style="display: flex; gap: 10px"><div style="flex: 1 1 0; display: flex; flex-direction: column; gap: 3px"><label for="spv" style="$LABEL$">Business share</label><input id="spv" type="text" inputmode="decimal" value="{{ sp.v }}" onChange="{{ setSpV }}" style="$FIELD$; text-align: right"></div><div style="flex: 1 1 0; display: flex; flex-direction: column; gap: 3px"><label for="spu" style="$LABEL$">Entered as</label><select id="spu" value="{{ sp.u }}" onChange="{{ setSpU }}" style="$FIELD$"><option value="%">Percent of each amount</option><option value="$">Dollars in total</option></select></div></div>
<div style="padding: 8px 10px; background: #F7F8FA; border: 1px solid $LINE$; font-weight: 600">{{ sp.line }}</div>
<div style="display: flex; flex-direction: column; gap: 3px"><label for="spc" style="$LABEL$">File the business share under</label><select id="spc" value="{{ sp.cat }}" onChange="{{ setSpC }}" style="$FIELD$"><sc-for list="{{ sp.opts }}" as="o" hint-placeholder-count="10"><option value="{{ o.v }}">{{ o.l }}</option></sc-for></select></div>
<div style="display: flex; flex-direction: column; gap: 3px"><label for="spw" style="$LABEL$">Reason for this share (shown to your accountant)</label><input id="spw" type="text" value="{{ sp.why }}" onChange="{{ setSpW }}" placeholder="For example: half the order was for the rental" style="$FIELD$"></div>
<sc-if value="{{ sp.hasErr }}" hint-placeholder-val="{{ false }}"><div role="alert" style="color: $BAD$; font-weight: 600">{{ sp.err }}</div></sc-if>
<div style="display: flex; justify-content: flex-end; gap: 8px"><button type="button" onClick="{{ closeSplit }}" style="$B2$">Cancel</button><button type="button" onClick="{{ doSplit }}" style="$B1$">Save split</button></div>
</div></div></sc-if>''')
script=JSFM+'''
var CATS=@0@, ACCN=@1@, G=@2@, STM=@3@, ABSALL=@4@, ABSFILED=@5@;
var RECEIPT=[['','POTTING SOIL X2',2798],['','HOSE FITTING',1610],['','TAX',352],['','TOTAL',4760]];
var ITEMSUG={towels:'Guest experience','printer ink':'Technology and office','bedside lamps':'Furnishings','phone case':'Personal'};
class Component extends DCLogic {
  constructor(p){ super(p); var sel={}; G.forEach(function(g){ if(g.sug) sel[g.k]=true; });
    this.state={done:{},off:{},sel:sel,cur:'Alder Property LLC',curTx:null,filter:'all',q:'',sk:'amt',sd:-1,pick:{},always:{},later:{},payee:'',paid:'',orders:false,log:[],lid:0,toast:null,err:'',split:null}; }
  left(g){ var d=this.state.done; return g.tx.filter(function(t){ return !d[t.id]; }); }
  commit(label,detail,ids,asg,extra){ var s=this.state, done=Object.assign({},s.done); ids.forEach(function(id){ done[id]=asg(id); });
    var e={i:s.lid+1,label:label,detail:detail,ids:ids}; var st=Object.assign({done:done,log:s.log.concat([e]),lid:s.lid+1,toast:{i:e.i,t:label},err:'',off:{},split:null},extra||{}); this.setState(st); }
  undo(i){ var s=this.state, e=s.log.filter(function(x){return x.i===i;})[0]; if(!e) return; var done=Object.assign({},s.done); e.ids.forEach(function(id){ delete done[id]; });
    this.setState({done:done,log:s.log.filter(function(x){return x.i!==i;}),toast:null}); }
  renderVals(){ var self=this, s=this.state, set=function(o){ self.setState(o); };
    var groups=G.map(function(g){ var L=self.left(g), amt=L.reduce(function(a,t){return a+t.a;},0); return {g:g,L:L,amt:amt,n:L.length}; }).filter(function(x){ return x.n>0; });
    var cnt={all:groups.length,sug:groups.filter(function(x){return x.g.sug&&!s.later[x.g.k];}).length,ans:groups.filter(function(x){return !x.g.sug&&!s.later[x.g.k];}).length,later:groups.filter(function(x){return s.later[x.g.k];}).length,done:s.log.length};
    var q=s.q.trim().toLowerCase();
    var vis=groups.filter(function(x){ var k=x.g.k, f=s.filter; if(q&&x.g.name.toLowerCase().indexOf(q)<0&&k.toLowerCase().indexOf(q)<0) return false;
      if(f==='sug') return !!x.g.sug&&!s.later[k]; if(f==='ans') return !x.g.sug&&!s.later[k]; if(f==='later') return !!s.later[k]; return true; });
    vis.sort(function(a,b){ var v= s.sk==='name'? (a.g.name<b.g.name?-1:1) : s.sk==='n'? a.n-b.n : a.amt-b.amt; return v*s.sd || (a.g.name<b.g.name?-1:1); });
    var curX=groups.filter(function(x){return x.g.k===s.cur;})[0]||null;
    var selV=vis.filter(function(x){return s.sel[x.g.k];}), selSug=selV.filter(function(x){return x.g.sug;});
    var sum=function(L,f){ return L.reduce(function(a,x){return a+f(x);},0); };
    var dflt=function(g){ return s.pick[g.k]!==undefined?s.pick[g.k]:(g.sug||(g.why==='personal'?'Personal':g.why==='related'?'Rent':'')); };
    var rows=vis.map(function(x){ var g=x.g, k=g.k, later=!!s.later[k], isCur=k===s.cur, pk=dflt(g);
      return {name:g.name,sub:g.sub,n:x.n,amt:fm(x.amt),short:g.short,sel:!!s.sel[k],cur:isCur?'true':'false',aria:'Select '+g.name,
        status:later?'Decide later':g.sug?'Suggested':'Needs your answer',tc:later?'#465366':g.sug?'#134680':'#8A4F00',tb:later?'#ECEFF3':g.sug?'#E7EFF9':'#FBEFD9',
        cat:pk||'None',cc:pk?'#16202E':'#5C6878',bg:isCur?'#E7EFF9':'transparent',bar:isCur?'#1B5FAD':'transparent',
        open:function(){ set({cur:k,curTx:null,err:'',off:{}}); }, stop:function(e){ e.stopPropagation(); },
        toggle:function(){ var o=Object.assign({},s.sel); if(o[k]) delete o[k]; else o[k]=true; set({sel:o}); }}; });
    var fl=function(id,label,n){ var on=s.filter===id; return {label:label,n:n,on:on?'true':'false',bg:on?'#16202E':'#FFFFFF',fg:on?'#FFFFFF':'#16202E',fw:on?600:500,pick:function(){ set({filter:id}); }}; };
    var filedAbs=ABSFILED+sum(G,function(g){ return g.tx.reduce(function(a,t){ return a+(s.done[t.id]?Math.abs(t.a):0); },0); });
    var pct=Math.floor(100*filedAbs/ABSALL), nLeft=sum(groups,function(x){return x.n;}), aLeft=sum(groups,function(x){return x.amt;});
    var hdr=function(k){ return function(){ set(s.sk===k?{sd:-s.sd}:{sk:k,sd:k==='name'?1:-1}); }; }, ar=function(k){ return s.sk===k?(s.sd>0?'\\u2191':'\\u2193'):''; };
    // pane
    var p=null, src=null;
    if(curX){ var g=curX.g, L=curX.L, on=L.filter(function(t){return !s.off[t.id];}), pk=dflt(g);
      var opts=CATS.map(function(c){return {v:c,l:c+(c===g.sug?' (suggested)':'')};}); opts.push({v:'Personal',l:'Personal (not a business expense)'});
      if(g.why==='related') opts.push({v:'Transfer between own accounts',l:'Transfer between my own accounts (not an expense)'});
      if(g.why==='fuel') opts.push({v:'Covered by mileage',l:'Covered by mileage (not counted again)'});
      var ct=(s.curTx&&L.filter(function(t){return t.id===s.curTx;})[0])||L[0];
      var isOrd=g.why==='orders';
      p={name:g.name+(g.sub?' '+g.sub:''),amt:fm(curX.amt),meta:pl(curX.n,'transaction')+' in review, '+MON[L[0].m]+' '+L[0].d+(L.length>1?' to '+MON[L[L.length-1].m]+' '+L[L.length-1].d:'')+', 2025',
        long:isOrd&&s.orders?'Order history added. Each order is named below. Tick the orders that belong to one category, file them, then repeat for the rest.':g.long,
        isOrders:isOrd&&!s.orders,isCheck:g.why==='check',isReceipt:g.why==='receipt',cat:pk,opts:opts,
        canAlways:['history','new','personal','fuel'].indexOf(g.why)>=0,always:!!s.always[g.k],alwaysText:'Always file '+g.name+' this way (creates a rule)',
        fileLabel:'File '+pl(on.length,'transaction'),txTitle:'Transactions in this group: '+on.length+' of '+L.length+' ticked, '+fm(sum(on,function(t){return t.a;})),
        tx:L.map(function(t){ var id=t.id; return {date:MON[t.m]+' '+t.d,acc:(isOrd&&s.orders?'Order: '+t.item:ACCN[t.acc]),amt:fm(t.a),on:!s.off[id],aria:'Include '+MON[t.m]+' '+t.d+' '+fm(t.a),bg:id===ct.id?'#E7EFF9':'transparent',
          show:function(){ set({curTx:id}); }, stop:function(e){ e.stopPropagation(); }, toggle:function(){ var o=Object.assign({},s.off); if(o[id]) delete o[id]; else o[id]=true; set({off:o}); }}; })};
      if(ct.acc===5){ src={title:'RECEIPT PHOTO  IMG_1940.JPG',page:'07/19/2025',note:'Read from a photo of a paper receipt. No statement line matches it.',lines:RECEIPT.map(function(l,i){return {date:'',who:l[1],amt:fm(l[2]),bg:i===3?'#FFE9A8':'transparent',fw:i===3?600:400};})}; }
      else { var S=STM[ct.acc+'-'+ct.m]||[], ix=0; S.forEach(function(l,i){ if(l[0]===ct.id) ix=i; }); var a=Math.max(0,Math.min(ix-2,S.length-5)), pg=1+Math.floor(ix/9), pgs=1+Math.ceil(S.length/9);
        src={title:ACCN[ct.acc].toUpperCase()+'  '+MON[ct.m].toUpperCase()+' 2025',page:'PAGE 2 OF 3',note:'Line '+(ix+1)+' of '+S.length+' read from the '+MON[ct.m]+' 2025 statement. The statement adds up to its printed totals.',
          lines:S.slice(a,a+5).map(function(l){ var h=l[0]===ct.id; return {date:MON[ct.m]+' '+l[1],who:l[2],amt:(l[4]?'+':'')+fm(l[3]),bg:h?'#FFE9A8':'transparent',fw:h?600:400}; })}; }
    }
    var curG=curX&&curX.g, onTx=curX?curX.L.filter(function(t){return !s.off[t.id];}):[];
    var next=function(k){ var i=-1; vis.forEach(function(x,j){ if(x.g.k===k) i=j; }); var n=vis[i+1]||vis[i-1]; return n?n.g.k:null; };
    var fileCur=function(catOverride){ if(!curG) return; var g=curG, cat=typeof catOverride==='string'?catOverride:p.cat;
      if(!onTx.length) return set({err:'Tick at least one transaction.'}); if(!cat) return set({err:'Choose a category first.'});
      if(g.why==='check'&&!s.payee.trim()&&cat!=='Personal') return set({err:'Enter who the check was written to.'});
      if(g.why==='receipt'&&cat!=='Personal'){ if(!s.paid) return set({err:'Say how the receipt was paid.'}); if(s.paid==='wait') return set({err:'This receipt will attach to the card charge when that statement arrives. Use Decide later.'}); }
      var ids=onTx.map(function(t){return t.id;}), amt=sum(onTx,function(t){return t.a;}), all=onTx.length===curX.n, rule=s.always[g.k]&&p.canAlways;
      self.commit((g.why==='check'&&s.payee.trim()?'Check 1088, '+s.payee.trim():g.name)+': '+pl(ids.length,'transaction')+' filed under '+cat, fm(amt)+(rule?'. Rule created: always '+cat+'.':'')+' Filed by you.', ids, function(){ return {cat:cat}; }, all?{cur:next(g.k),curTx:null}:{}); };
    var bulk=function(L,label,asg,extra){ var ids=[], amt=0; L.forEach(function(x){ x.L.forEach(function(t){ ids.push(t.id); amt+=t.a; }); }); if(!ids.length) return;
      var o=Object.assign({},s.sel); L.forEach(function(x){ delete o[x.g.k]; }); var ex={sel:o}; if(L.some(function(x){return x.g.k===s.cur;})) ex.cur=null;
      self.commit(label(L.length,ids.length), fm(amt)+'. Filed by you.', ids, asg, ex); };
    var txg={}; G.forEach(function(g){ g.tx.forEach(function(t){ txg[t.id]=g; }); });
    // split dialog
    var sp=null; if(s.split){ var tot=sum(onTx,function(t){return t.a;}), v=parseFloat(String(s.split.v).replace(/[$,%\\s]/g,'')), b=s.split.u==='%'?Math.round(tot*v/100):Math.round(v*100), ok=isFinite(v)&&b>=0&&b<=tot;
      sp={what:(curG?curG.name:'')+': '+pl(onTx.length,'ticked transaction')+', '+fm(tot)+' in total',v:s.split.v,u:s.split.u,cat:s.split.cat,why:s.split.why,opts:CATS.map(function(c){return {v:c,l:c};}),
        line:ok?'Business '+fm(b)+' + personal '+fm(tot-b)+' = '+fm(tot):'Enter a share between $0.00 and '+fm(tot),err:s.split.err||'',hasErr:!!s.split.err,ok:ok,b:b,tot:tot}; }
    var upS=function(k){ return function(e){ var o=Object.assign({},s.split); o[k]=e.target.value; o.err=''; set({split:o}); }; };
    return { pct:pct,pctw:Math.min(100,pct)+'%',left:pl(nLeft,'transaction')+' left, '+fm(aLeft),canStop:pct>=90&&nLeft>0,
      filters:[fl('all','All',cnt.all),fl('sug','Suggested',cnt.sug),fl('ans','Needs your answer',cnt.ans),fl('later','Decide later',cnt.later),fl('done','Filed this session',cnt.done)],
      q:s.q,setQ:function(e){ set({q:e.target.value}); },showQueue:s.filter!=='done',showDone:s.filter==='done',
      selText:selV.length?selV.length+' selected, '+pl(sum(selV,function(x){return x.n;}),'transaction')+', '+fm(sum(selV,function(x){return x.amt;})):'No rows selected',
      acceptLabel:'Accept '+selSug.length+' suggested '+(selSug.length===1?'category':'categories'),noSug:!selSug.length,sugOp:selSug.length?1:0.45,noSel:!selV.length,selOp:selV.length?1:0.45,
      bulkAccept:function(){ bulk(selSug,function(m,n){ return 'Accepted suggested categories for '+pl(m,'merchant')+', '+pl(n,'transaction'); },function(id){ var g=txg[id]; return {cat:s.pick[g.k]||g.sug}; }); },
      bulkPersonal:function(){ bulk(selV,function(m,n){ return pl(m,'merchant')+' marked personal, '+pl(n,'transaction'); },function(){ return {cat:'Personal'}; }); },
      bulkLater:function(){ var o=Object.assign({},s.later); selV.forEach(function(x){ o[x.g.k]=true; }); set({later:o,sel:{}}); },
      allSel:vis.length>0&&selV.length===vis.length,toggleAll:function(){ var o=Object.assign({},s.sel), all=selV.length===vis.length; vis.forEach(function(x){ if(all) delete o[x.g.k]; else o[x.g.k]=true; }); set({sel:o}); },
      sortName:hdr('name'),sortN:hdr('n'),sortAmt:hdr('amt'),arName:ar('name'),arN:ar('n'),arAmt:ar('amt'),
      rows:rows,footLabel:pl(vis.length,'merchant')+' shown',footN:sum(vis,function(x){return x.n;}),footAmt:fm(sum(vis,function(x){return x.amt;})),
      empty:!vis.length,emptyTitle:groups.length?'No rows match':'The review queue is empty',emptyText:groups.length?'Clear the filter or choose another view.':'Every 2025 transaction is filed. New documents that need you will appear here.',
      log:s.log.slice().reverse().map(function(e){ return {label:e.label,detail:e.detail,undo:function(){ self.undo(e.i); }}; }),noLog:!s.log.length,
      hasToast:!!s.toast,toast:s.toast?s.toast.t:'',undoLast:function(){ if(s.toast) self.undo(s.toast.i); },hideToast:function(){ set({toast:null}); },
      hasPane:!!p,noPane:!p,p:p||{opts:[],tx:[]},src:src||{lines:[]},payee:s.payee,setPayee:function(e){ set({payee:e.target.value,err:''}); },paid:s.paid,setPaid:function(e){ set({paid:e.target.value,err:''}); },
      setCat:function(e){ var o=Object.assign({},s.pick); o[s.cur]=e.target.value; set({pick:o,err:''}); },toggleAlways:function(){ var o=Object.assign({},s.always); o[s.cur]=!o[s.cur]; set({always:o}); },
      hasErr:!!s.err,err:s.err,fileCur:fileCur,personalCur:function(){ fileCur('Personal'); },
      laterCur:function(){ if(!curG) return; var o=Object.assign({},s.later); o[curG.k]=true; set({later:o,cur:next(curG.k),curTx:null,err:''}); },
      addOrders:function(){ set({orders:true}); },
      openSplit:function(){ if(!onTx.length) return set({err:'Tick at least one transaction.'}); set({split:{v:'50',u:'%',cat:(p&&CATS.indexOf(p.cat)>=0)?p.cat:CATS[0],why:'',err:''},err:''}); },
      splitOpen:!!sp,sp:sp||{opts:[]},setSpV:upS('v'),setSpU:upS('u'),setSpC:upS('cat'),setSpW:upS('why'),closeSplit:function(){ set({split:null}); },
      doSplit:function(){ var o=Object.assign({},s.split); if(!sp.ok){ o.err='Enter a business share that is not more than the total.'; return set({split:o}); } if(!s.split.why.trim()){ o.err='Give the reason for this share. Your accountant may ask.'; return set({split:o}); }
        var ids=onTx.map(function(t){return t.id;}), cat=s.split.cat, all=onTx.length===curX.n;
        self.commit(curG.name+': '+pl(ids.length,'transaction')+' split, '+fm(sp.b)+' business under '+cat, 'Full amount '+fm(sp.tot)+', personal '+fm(sp.tot-sp.b)+'. Reason: '+s.split.why.trim(), ids, function(){ return {cat:cat,split:true}; }, all?{cur:next(curG.k),curTx:null}:{}); }
    };
  }
}'''
for i,v in enumerate([js(D.CATS),js(D.ACC),js(G),js(STM),str(absall),str(absfiled)]): script=script.replace('@%d@'%i,v)
write('Review.dc.html',doc('Needs review','review',content,script,overlays=overlay))
