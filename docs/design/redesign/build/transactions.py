from ui import *
import data as D
TX=[[t['id'],t['m'],t['d'],t['who'],t['a'],t['acc'],t['cat'] or '',t['by'] or '',{'expense':0,'income':1,'transfer':2}[t['kind']],t['biz'] if t['biz'] is not None else -1,t['holder'] or '',t['sug'] or ''] for t in D.T]
STM={}
for t in D.T: STM.setdefault(f"{t['acc']}-{t['m']}",[]).append([t['id'],t['d'],t['who'].upper(),t['a'],1 if t['kind']=='income' else 0])
SEL=next(t['id'] for t in D.T if t['who']=='Fieldway Market' and t['m']==11)
def fsel(id,label,opts,val,fn,w=150):
    return tpl('<div style="display: flex; flex-direction: column; gap: 2px"><label for="$id$" style="font-size: 11px; font-weight: 600; color: $T2$">$label$</label><select id="$id$" value="{{ $val$ }}" onChange="{{ $fn$ }}" style="$FIELD$; height: 28px; width: $w$px; padding: 0 4px">$opts$</select></div>',id=id,label=label,opts=opts,val=val,fn=fn,w=w)
opt=lambda L:''.join(f'<option value="{v}">{l}</option>' for v,l in L)
filters=fsel('f-type','Type',opt([('0','Expenses'),('1','Income'),('2','Transfers'),('','All types')]),'fType','setType',110)+fsel('f-cat','Category',opt([('','All categories')]+[(c,c) for c in D.CATS]+[('Personal','Personal'),('?','Not filed (in review)')]),'fCat','setCat',150)+fsel('f-acc','Account',opt([('','All accounts')]+[(str(i),a) for i,a in enumerate(D.ACC)]),'fAcc','setAcc',140)+fsel('f-by','Filed by',opt([('','Anyone'),('You','You'),('Rule','A rule'),('?','Not filed')]),'fBy','setBy',110)
content=tpl('''<div style="padding: 16px 20px 0; display: flex; flex-direction: column; gap: 12px; flex: 1 1 auto; min-height: 0">
$HEAD$
<div style="display: flex; gap: 12px; flex: 1 1 auto; min-height: 0; padding-bottom: 14px">
<section aria-label="Register" style="$PANELS$; flex: 1 1 auto; min-width: 0; display: flex; flex-direction: column">
<div style="display: flex; align-items: flex-end; gap: 10px; padding: 8px 10px 9px; border-bottom: 1px solid $LINE$">
<div style="display: flex; flex-direction: column; gap: 2px; flex: 1 1 0; min-width: 90px"><label for="f-q" style="font-size: 11px; font-weight: 600; color: $T2$">Search</label><div style="position: relative"><span style="position: absolute; left: 8px; top: 6px; color: $T3$; display: flex">$IS$</span><input id="f-q" type="search" placeholder="Merchant or amount" value="{{ q }}" onChange="{{ setQ }}" style="$FIELD$; height: 28px; width: 100%; padding-left: 30px"></div></div>
$FILTERS$
<button type="button" onClick="{{ clear }}" style="$B3$; height: 28px">Clear filters</button>
</div>
<div style="flex: 1 1 auto; min-height: 0; overflow: auto">
<table class="t rows stick" style="width: 100%; table-layout: fixed">
<thead><tr>
<th scope="col" style="width: 7.5%; $TH$"><button type="button" onClick="{{ sortDate }}" style="$THB$">Date {{ arDate }}</button></th>
<th scope="col" style="width: 23%; $TH$"><button type="button" onClick="{{ sortName }}" style="$THB$">Merchant or payee {{ arName }}</button></th>
<th scope="col" style="width: 16.5%; $TH$">Account</th>
<th scope="col" style="width: 17.5%; $TH$">Category</th>
<th scope="col" style="width: 7.5%; $TH$">Filed by</th>
<th scope="col" style="width: 10.5%; $TH$; text-align: right"><button type="button" onClick="{{ sortAmt }}" style="$THB$">Amount {{ arAmt }}</button></th>
<th scope="col" style="width: 17.5%; $TH$; text-align: right">Counted as expense</th>
</tr></thead>
<tbody>
<sc-for list="{{ rows }}" as="r" hint-placeholder-count="18">
<tr onClick="{{ r.open }}" aria-selected="{{ r.cur }}" style="background-color: {{ r.bg }}">
<td style="$TD$; white-space: nowrap; box-shadow: inset 3px 0 0 {{ r.bar }}">{{ r.date }}</td>
<th scope="row" style="$TD$; text-align: left; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">{{ r.who }} <span style="display: {{ r.tagD }}; margin-left: 4px; padding: 0 6px; border-radius: 3px; font-size: 11.5px; line-height: 18px; font-weight: 600; color: $NEU$; background: $NEUBG$">{{ r.tag }}</span></th>
<td style="$TD$; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; color: $T2$">{{ r.acc }}</td>
<td style="$TD$; white-space: nowrap; overflow: hidden; text-overflow: ellipsis"><span style="padding: {{ r.cp }}; border-radius: 3px; font-size: {{ r.cfs }}; font-weight: {{ r.cfw }}; color: {{ r.cc }}; background: {{ r.cb }}">{{ r.cat }}</span></td>
<td style="$TD$; color: {{ r.byc }}">{{ r.by }}</td>
<td style="$TD$; text-align: right">{{ r.amt }}</td>
<td style="$TD$; text-align: right; font-weight: 600; color: {{ r.cntc }}">{{ r.cnt }}</td>
</tr>
</sc-for>
</tbody>
<tfoot><tr><td style="$TF$"><br></td><td style="$TF$">{{ footLabel }}</td><td style="$TF$"><br></td><td style="$TF$"><br></td><td style="$TF$"><br></td><td style="$TF$; text-align: right">{{ footAmt }}</td><td style="$TF$; text-align: right">{{ footCnt }}</td></tr></tfoot>
</table>
<sc-if value="{{ empty }}" hint-placeholder-val="{{ false }}"><div style="padding: 28px 16px; text-align: center; color: $T2$"><div style="font-weight: 700; color: $INK$">No transactions match these filters</div><div>Shorten the search or choose Clear filters.</div></div></sc-if>
</div>
</section>
<aside aria-label="Transaction details" style="$PANELS$; flex: none; width: 330px; display: flex; flex-direction: column; min-height: 0; overflow: auto">
<div style="padding: 10px 14px; border-bottom: 1px solid $LINE$"><div style="font-size: 11px; font-weight: 700; letter-spacing: 0.07em; color: $T3$">SELECTED TRANSACTION</div><div style="display: flex; align-items: baseline; justify-content: space-between; gap: 10px"><h2 style="margin: 0; font-size: 16px; line-height: 22px; font-weight: 700; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">{{ p.who }}</h2><span style="font-size: 16px; font-weight: 700; flex: none">{{ p.amt }}</span></div><div style="$SUB$">{{ p.meta }}</div></div>
<div style="padding: 6px 14px 8px; border-bottom: 1px solid $LINE$">
<sc-for list="{{ p.fields }}" as="f" hint-placeholder-count="6"><div style="display: flex; justify-content: space-between; gap: 12px; padding: 4px 0; border-bottom: 1px solid #EEF1F4"><span style="color: $T2$; flex: none">{{ f.l }}</span><span style="font-weight: 600; text-align: right">{{ f.v }}</span></div></sc-for>
<div style="display: flex; gap: 8px; margin-top: 10px"><a href="Detail.dc.html" style="$B1$">Open transaction detail</a><a href="{{ p.reviewHref }}" style="$B2$; display: {{ p.reviewD }}">Open in Needs review</a></div>
</div>
<div style="padding: 10px 14px 14px; display: flex; flex-direction: column; gap: 6px"><span style="$LABEL$">Source document</span>
<div style="border: 1px solid $LINE2$; background: #FBFBF9; padding: 8px 10px; font-family: $MONO$; font-size: 11.5px; line-height: 17px"><div style="display: flex; justify-content: space-between; gap: 8px; padding-bottom: 5px; margin-bottom: 4px; border-bottom: 1px solid $INK$; font-weight: 600"><span>{{ src.title }}</span><span>{{ src.page }}</span></div>
<sc-for list="{{ src.lines }}" as="l" hint-placeholder-count="7"><div style="display: flex; gap: 10px; padding: 1px 4px; background: {{ l.bg }}; font-weight: {{ l.fw }}"><span style="width: 46px; flex: none">{{ l.date }}</span><span style="flex: 1 1 auto; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">{{ l.who }}</span><span>{{ l.amt }}</span></div></sc-for>
</div><div style="$SUB$">{{ src.note }}</div></div>
</aside>
</div>
</div>''',HEAD=pagehead('Transactions','The full 2025 register: every line read from your statements, the category it is filed under and who filed it.',f'<span style="{SUB}">{len(D.T)} transactions from 56 statements and 1 receipt</span>'),FILTERS=filters,IS=ic('search',16),THB=f'all: unset; cursor: pointer; font-weight: 600; color: {T2}; white-space: nowrap')
script=JSFM+'''
var ACCN=@1@, TX=@0@, STM=@2@, FIRST=@3@;
class Component extends DCLogic {
  constructor(p){ super(p); this.state={q:'',fType:'0',fCat:'',fAcc:'',fBy:'',sk:'date',sd:-1,cur:FIRST}; }
  renderVals(){ var self=this, s=this.state, set=function(o){ self.setState(o); };
    var cnt=function(t){ if(t[8]!==0||!t[6]||t[6]==='Personal') return null; return t[9]>=0?t[9]:t[4]; };
    var q=s.q.trim().toLowerCase().replace(/[$,]/g,'');
    var L=TX.filter(function(t){ if(s.fType!==''&&String(t[8])!==s.fType) return false; if(s.fCat==='?'){ if(t[6]) return false; } else if(s.fCat&&t[6]!==s.fCat) return false;
      if(s.fAcc!==''&&String(t[5])!==s.fAcc) return false; if(s.fBy==='?'){ if(t[7]) return false; } else if(s.fBy&&t[7]!==s.fBy) return false;
      if(q&&(t[3]+' '+(t[4]/100).toFixed(2)+' '+t[10]).toLowerCase().indexOf(q)<0) return false; return true; });
    L.sort(function(a,b){ var v=s.sk==='name'?(a[3]<b[3]?-1:a[3]>b[3]?1:0):s.sk==='amt'?a[4]-b[4]:(a[1]*40+a[2])-(b[1]*40+b[2]); return v*s.sd||a[0]-b[0]; });
    var rows=L.map(function(t){ var c=cnt(t), isCur=t[0]===s.cur, un=!t[6], tag=t[4]<0?'Refund':t[9]>=0?'Split':t[10]?'Card: '+t[10]:'';
      return {date:MON[t[1]]+' '+t[2],who:t[3],tag:tag,tagD:tag?'inline-block':'none',acc:ACCN[t[5]],cat:un?'Needs review':t[6],
        cp:un?'1px 6px':'0',cfs:un?'12px':'13px',cfw:un?600:400,cc:un?'#8A4F00':t[8]===2?'#5C6878':'#16202E',cb:un?'#FBEFD9':'transparent',
        by:t[7]||'Not filed',byc:t[7]?'#16202E':'#5C6878',amt:(t[8]===1?'+':'')+fm(t[4]),cnt:c===null?(t[8]===0?(un?'Not yet':'$0.00'):'n/a'):fm(c),cntc:c===null?'#5C6878':'#16202E',
        cur:isCur?'true':'false',bg:isCur?'#E7EFF9':'transparent',bar:isCur?'#1B5FAD':'transparent',open:function(){ set({cur:t[0]}); }}; });
    var one=s.fType!=='', sumA=L.reduce(function(a,t){return a+t[4];},0), sumC=L.reduce(function(a,t){return a+(cnt(t)||0);},0);
    var hdr=function(k){ return function(){ set(s.sk===k?{sd:-s.sd}:{sk:k,sd:k==='name'?1:-1}); }; }, ar=function(k){ return s.sk===k?(s.sd>0?'\\u2191':'\\u2193'):''; };
    var t=TX.filter(function(x){return x[0]===s.cur;})[0]||TX[0], c=cnt(t), S=STM[t[5]+'-'+t[1]]||[], ix=0; S.forEach(function(l,i){ if(l[0]===t[0]) ix=i; });
    var a=Math.max(0,Math.min(ix-3,S.length-7)), kind=['Expense','Income','Transfer between own accounts'][t[8]];
    var fields=[{l:'Date',v:MON[t[1]]+' '+t[2]+', 2025'},{l:'Type',v:kind},{l:'Account',v:ACCN[t[5]]+(t[10]?', cardholder '+t[10]:'')},{l:'Category',v:t[6]||('Not filed'+(t[11]?', suggested '+t[11]:''))},{l:'Amount on statement',v:fm(t[4])}];
    if(t[8]===0) fields.push({l:'Counted as business expense',v:c===null?(t[6]?'$0.00':'Not yet, in review'):fm(c)+(t[9]>=0?' ('+Math.round(100*t[9]/t[4])+'% share)':'')});
    fields.push({l:'Filed by',v:t[7]==='Rule'?'A rule: always '+t[6]:t[7]==='You'?'You':'Not filed'});
    return { q:s.q,setQ:function(e){ set({q:e.target.value}); },fType:s.fType,fCat:s.fCat,fAcc:s.fAcc,fBy:s.fBy,
      setType:function(e){ set({fType:e.target.value}); },setCat:function(e){ set({fCat:e.target.value}); },setAcc:function(e){ set({fAcc:e.target.value}); },setBy:function(e){ set({fBy:e.target.value}); },
      clear:function(){ set({q:'',fType:'',fCat:'',fAcc:'',fBy:''}); },sortDate:hdr('date'),sortName:hdr('name'),sortAmt:hdr('amt'),arDate:ar('date'),arName:ar('name'),arAmt:ar('amt'),
      rows:rows,empty:!L.length,footLabel:pl(L.length,'transaction')+' shown',footAmt:one?fm(sumA):'Mixed types',footCnt:(s.fType===''||s.fType==='0')?fm(sumC):'n/a',
      p:{who:t[3],amt:fm(t[4]),meta:MON[t[1]]+' '+t[2]+', 2025, '+ACCN[t[5]],fields:fields,reviewHref:'Review.dc.html',reviewD:t[6]?'none':'inline-flex'},
      src:{title:ACCN[t[5]].toUpperCase()+'  '+MON[t[1]].toUpperCase()+' 2025',page:(t[5]===5?'RECEIPT':'PAGE 2 OF 3'),note:t[5]===5?'Read from a receipt photo. No statement line matches it yet.':'Line '+(ix+1)+' of '+S.length+' read from this statement. The statement adds up to its printed totals.',
        lines:S.slice(a,a+7).map(function(l){ var h=l[0]===t[0]; return {date:MON[t[1]]+' '+l[1],who:l[2],amt:(l[4]?'+':'')+fm(l[3]),bg:h?'#FFE9A8':'transparent',fw:h?600:400}; })}
    };
  }
}'''
for i,v in enumerate([js(TX),js(D.ACC),js(STM),str(SEL)]): script=script.replace('@%d@'%i,v)
write('Transactions.dc.html',doc('Transactions','transactions',content,script))
