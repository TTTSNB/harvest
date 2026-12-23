from ui import *
import data as D
FN=['Checking 4410','Card 7723','Store card 1180','PayPal','Venmo']
docs=[]
def add(name,typ,src,period,added,lines,st,grp,**o): docs.append(dict(id=len(docs)+1,name=name,type=typ,src=src,period=period,added=added,lines=lines,st=st,grp=grp,ord=o.get('ord',0),sens=o.get('sens',0)))
for a in range(5):
    for m in range(12):
        c=D.cov(a,m); n=len([t for t in D.T if t['acc']==a and t['m']==m]); ext='csv' if a>2 else 'pdf'
        if c=='none': continue
        if c=='missing': add('No file yet','Statement',D.ACC[a],f'{D.M[m]} 2025','',-1,'missing','stmt',ord=m)
        else: add(f'{FN[a]}, {D.M[m]} 2025.{ext}','Statement',D.ACC[a],f'{D.M[m]} 2025','Oct 12, 2025' if m<9 else 'Feb 3, 2026',5 if c=='bad' else n,'bad' if c=='bad' else 'ok','stmt',ord=m)
add('Tax summary.gsheet','Link file','Google Sheets shortcut','','Feb 3, 2026',-1,'unsup','other',ord=12)
add('IMG_1940.jpg','Receipt photo','Corner Garden Supply','Jul 19, 2025','Jul 21, 2025',4,'review','receipt',ord=6)
for n,o,d in [('Food bank receipt.pdf','Lakeland Food Bank','Mar 8, 2025'),('Library fund letter.pdf','Friends of the Library','Jun 30, 2025'),('Shelter donation.pdf','Prairie Animal Shelter','Dec 12, 2025')]: add(n,'Donation receipt',o,d,'Feb 3, 2026',1,'read','receipt',ord=11)
add('W-2 Alder Falls Clinic.pdf','Tax form W-2','Alder Falls Clinic','2025','Feb 3, 2026',6,'confirm','tax',ord=12)
add('1099-K StayFinder.pdf','Tax form 1099-K','StayFinder','2025','Feb 3, 2026',14,'confirmed','tax',ord=12)
add('W-9 J Rowe.pdf','W-9','J. Rowe','2025','Feb 3, 2026',-1,'sens','tax',ord=12,sens=1)
add('Rental workbook 2024.xlsx','Prior-year workbook','Your 2024 workbook','2024','Feb 3, 2026',214,'read','other',ord=12)
nfiles=len([d for d in docs if d['st']!='missing'])
print(len(docs),nfiles)
content=tpl('''<div style="padding: 16px 20px 0; display: flex; flex-direction: column; gap: 12px; flex: 1 1 auto; min-height: 0">
$HEAD$
<section aria-label="Add documents" style="background: #FFFFFF; border: 1px dashed $LINE2$; border-radius: 4px; padding: 10px 14px; display: flex; align-items: center; gap: 14px">
<span style="color: $T2$; display: flex">$IDOC$</span>
<sc-if value="{{ idle }}" hint-placeholder-val="{{ true }}"><div style="flex: 1 1 auto; min-width: 0"><div style="font-weight: 700">Add documents</div><div style="$SUB$">Drop files or folders here. Statements (PDF, CSV), receipts and photos, tax forms and old workbooks are read on this PC. Anything saved to the HARVEST Inbox folder is added automatically.</div></div><button type="button" onClick="{{ start }}" style="$B1$">Choose files</button><button type="button" onClick="{{ start }}" style="$B2$">Choose folder</button></sc-if>
<sc-if value="{{ reading }}" hint-placeholder-val="{{ false }}"><div role="status" style="flex: 1 1 auto; min-width: 0"><div style="display: flex; justify-content: space-between; gap: 12px"><span style="font-weight: 700">{{ readTitle }}</span><span style="color: $T2$">{{ readFile }}</span></div><div style="height: 6px; background: #DDE2E9; margin: 6px 0 4px"><div style="height: 6px; background: $ACC$; width: {{ readW }}"></div></div><div style="$SUB$">You can keep working. Anything that needs you will be listed in Needs review or marked here.</div></div></sc-if>
<sc-if value="{{ finished }}" hint-placeholder-val="{{ false }}"><div role="status" style="flex: 1 1 auto; min-width: 0"><div style="font-weight: 700">4 files read: 1 added, 1 attached, 1 already here, 1 not supported</div>
<div style="display: flex; flex-wrap: wrap; gap: 2px 22px; margin-top: 3px; font-size: 12px; line-height: 18px"><span><b>Card 7723, Aug 2025.pdf</b> Added. Adds up. Fills the missing August statement.</span><span><b>IMG_2207.jpg</b> Attached to a card charge already recorded. Not counted twice.</span><span><b>Checking 4410, May 2025.pdf</b> Already here. Nothing changed.</span><span><b>Budget notes.gdoc</b> Not supported: a link, not a file. Kept and listed below.</span></div></div><button type="button" onClick="{{ dismiss }}" style="$B2$">Dismiss</button></sc-if>
</section>
<div style="display: flex; gap: 12px; flex: 1 1 auto; min-height: 0; padding-bottom: 14px">
<section aria-label="Document list" style="$PANELS$; flex: 1 1 auto; min-width: 0; display: flex; flex-direction: column">
<div style="display: flex; align-items: center; gap: 8px; padding: 8px 10px; border-bottom: 1px solid $LINE$">
<div role="group" aria-label="Show" style="display: flex"><sc-for list="{{ filters }}" as="f" hint-placeholder-count="5"><button type="button" onClick="{{ f.pick }}" aria-pressed="{{ f.on }}" style="height: 28px; padding: 0 10px; margin-right: -1px; border: 1px solid $LINE2$; font-size: 13px; cursor: pointer; white-space: nowrap; background: {{ f.bg }}; color: {{ f.fg }}; font-weight: {{ f.fw }}">{{ f.label }} <span style="font-weight: 600; opacity: 0.8">{{ f.n }}</span></button></sc-for></div>
<div style="position: relative; margin-left: auto; width: 200px"><span style="position: absolute; left: 8px; top: 6px; color: $T3$; display: flex">$IS$</span><input type="search" aria-label="Filter by file name" placeholder="Filter by file name" value="{{ q }}" onChange="{{ setQ }}" style="$FIELD$; height: 28px; width: 100%; padding-left: 30px"></div>
</div>
<div style="flex: 1 1 auto; min-height: 0; overflow: auto">
<table class="t rows stick" style="width: 100%; table-layout: fixed">
<thead><tr>
<th scope="col" style="width: 28%; $TH$"><button type="button" onClick="{{ sortName }}" style="$THB$">File name {{ arName }}</button></th>
<th scope="col" style="width: 13%; $TH$">Type</th>
<th scope="col" style="width: 17.5%; $TH$">Account or source</th>
<th scope="col" style="width: 11%; $TH$"><button type="button" onClick="{{ sortPeriod }}" style="$THB$">Period {{ arPeriod }}</button></th>
<th scope="col" style="width: 11%; $TH$">Added</th>
<th scope="col" style="width: 5%; $TH$; text-align: right">Lines</th>
<th scope="col" style="width: 14.5%; $TH$"><button type="button" onClick="{{ sortStatus }}" style="$THB$">Status {{ arStatus }}</button></th>
</tr></thead>
<tbody>
<sc-for list="{{ rows }}" as="r" hint-placeholder-count="18">
<tr onClick="{{ r.open }}" aria-selected="{{ r.cur }}" style="background-color: {{ r.bg }}">
<th scope="row" style="$TD$; text-align: left; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; box-shadow: inset 3px 0 0 {{ r.bar }}; color: {{ r.nc }}">{{ r.name }}</th>
<td style="$TD$; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">{{ r.type }}</td>
<td style="$TD$; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; color: $T2$">{{ r.src }}</td>
<td style="$TD$; white-space: nowrap">{{ r.period }}</td>
<td style="$TD$; white-space: nowrap; color: $T2$">{{ r.added }}</td>
<td style="$TD$; text-align: right">{{ r.lines }}</td>
<td style="$TD$"><span style="display: inline-block; padding: 0 7px; border-radius: 3px; font-size: 12px; line-height: 20px; font-weight: 600; white-space: nowrap; color: {{ r.tc }}; background: {{ r.tb }}">{{ r.status }}</span></td>
</tr>
</sc-for>
</tbody>
<tfoot><tr><td style="$TF$">{{ footLabel }}</td><td style="$TF$"><br></td><td style="$TF$"><br></td><td style="$TF$"><br></td><td style="$TF$"><br></td><td style="$TF$; text-align: right">{{ footLines }}</td><td style="$TF$"><br></td></tr></tfoot>
</table>
<sc-if value="{{ empty }}" hint-placeholder-val="{{ false }}"><div style="padding: 28px 16px; text-align: center; color: $T2$"><div style="font-weight: 700; color: $INK$">{{ emptyTitle }}</div><div>{{ emptyText }}</div></div></sc-if>
</div>
</section>
<aside aria-label="Document details" style="$PANELS$; flex: none; width: 345px; display: flex; flex-direction: column; min-height: 0; overflow: auto">
<div style="padding: 10px 14px; border-bottom: 1px solid $LINE$"><div style="font-size: 11px; font-weight: 700; letter-spacing: 0.07em; color: $T3$">SELECTED DOCUMENT</div><h2 style="margin: 0; font-size: 15px; line-height: 22px; font-weight: 700; overflow-wrap: anywhere">{{ p.title }}</h2><div style="margin-top: 4px"><span style="display: inline-block; padding: 0 7px; border-radius: 3px; font-size: 12px; line-height: 20px; font-weight: 600; color: {{ p.tc }}; background: {{ p.tb }}">{{ p.status }}</span></div></div>
<div style="padding: 10px 14px; border-bottom: 1px solid $LINE$; display: flex; flex-direction: column; gap: 8px"><div><div style="$LABEL$">What this status means</div><div style="line-height: 19px">{{ p.what }}</div></div>
<sc-if value="{{ p.hasSum }}" hint-placeholder-val="{{ false }}"><div style="border: 1px solid $LINE$"><sc-for list="{{ p.sum }}" as="x" hint-placeholder-count="3"><div style="display: flex; justify-content: space-between; padding: 5px 10px; border-bottom: 1px solid #EEF1F4; font-weight: {{ x.fw }}"><span>{{ x.l }}</span><span>{{ x.v }}</span></div></sc-for></div></sc-if>
<div><div style="$LABEL$">What to do</div><div style="line-height: 19px">{{ p.todo }}</div></div>
<div style="display: flex; gap: 8px; flex-wrap: wrap"><sc-for list="{{ p.acts }}" as="a" hint-placeholder-count="2"><button type="button" onClick="{{ a.run }}" style="$BTN$; background: {{ a.bg }}; color: {{ a.fg }}; border: 1px solid {{ a.bd }}">{{ a.label }}</button></sc-for></div>
</div>
<div style="padding: 6px 14px 12px">
<sc-for list="{{ p.fields }}" as="f" hint-placeholder-count="5"><div style="display: flex; justify-content: space-between; gap: 12px; padding: 4px 0; border-bottom: 1px solid #EEF1F4"><span style="color: $T2$; flex: none">{{ f.l }}</span><span style="font-weight: 600; text-align: right; overflow-wrap: anywhere">{{ f.v }}</span></div></sc-for>
</div>
</aside>
</div>
</div>''',HEAD=pagehead('Documents','Every file added for 2025: what it is, the period it covers and whether it was read. Originals are kept unchanged on this PC.','<span style="'+SUB+'">{{ summary }}</span>'),IDOC=ic('documents',22),IS=ic('search',16),THB=f'all: unset; cursor: pointer; font-weight: 600; color: {T2}; white-space: nowrap')
overlay=tpl('''<sc-if value="{{ hasNote }}" hint-placeholder-val="{{ false }}"><div role="status" style="position: absolute; left: 244px; bottom: 40px; display: flex; align-items: center; gap: 10px; padding: 8px 12px; background: $INK$; color: #FFFFFF; border-radius: 4px; z-index: 10"><span>{{ note }}</span><button type="button" onClick="{{ undoNote }}" style="$BTN$; height: 24px; background: transparent; color: #FFFFFF; border: 1px solid #8A95A5; display: {{ undoD }}">Undo</button><button type="button" onClick="{{ hideNote }}" style="$BTN$; height: 24px; background: transparent; color: #FFFFFF; border: 1px solid transparent">Dismiss</button></div></sc-if>''')
script=JSFM+'''
var DOCS=@0@;
var ST={ok:['Read, adds up','#1D6843','#E4F1EA',0],bad:['Does not add up','#A52A1F','#FAE8E5',3],missing:['Missing','#A52A1F','#FAE8E5',3],unsup:['Not supported','#A52A1F','#FAE8E5',3],review:['Needs review','#8A4F00','#FBEFD9',2],confirm:['Read, to confirm','#8A4F00','#FBEFD9',2],
  confirmed:['Read, confirmed','#1D6843','#E4F1EA',0],read:['Read','#1D6843','#E4F1EA',0],sens:['Kept, sensitive','#465366','#ECEFF3',1],none:['No statement','#465366','#ECEFF3',1],removed:['Removed','#465366','#ECEFF3',1]};
class Component extends DCLogic {
  constructor(p){ super(p); var bad=DOCS.filter(function(d){return d.st==='bad';})[0]; this.state={ov:{},extra:[],filter:'all',q:'',sk:'status',sd:-1,cur:bad.id,step:0,note:'',undo:null}; }
  componentWillUnmount(){ clearTimeout(this.tm); }
  renderVals(){ var self=this, s=this.state, set=function(o){ self.setState(o); };
    var all=DOCS.concat(s.extra).map(function(d){ var o=s.ov[d.id]; return o?Object.assign({},d,o):d; }).filter(function(d){ return d.st!=='gone'; });
    var att=function(d){ return ST[d.st][3]===3; };
    var cnt={all:all.length,att:all.filter(att).length,stmt:all.filter(function(d){return d.grp==='stmt';}).length,receipt:all.filter(function(d){return d.grp==='receipt';}).length,tax:all.filter(function(d){return d.grp==='tax';}).length,other:all.filter(function(d){return d.grp==='other';}).length};
    var q=s.q.trim().toLowerCase();
    var L=all.filter(function(d){ if(q&&(d.name+' '+d.src).toLowerCase().indexOf(q)<0) return false; if(s.filter==='att') return att(d); if(s.filter!=='all') return d.grp===s.filter; return true; });
    L.sort(function(a,b){ var v=s.sk==='name'?(a.name<b.name?-1:a.name>b.name?1:0):s.sk==='period'?a.ord-b.ord:ST[a.st][3]-ST[b.st][3]; return v*s.sd||a.id-b.id; });
    var fl=function(id,label,n){ var on=s.filter===id; return {label:label,n:n,on:on?'true':'false',bg:on?'#16202E':'#FFFFFF',fg:on?'#FFFFFF':'#16202E',fw:on?600:500,pick:function(){ set({filter:id}); }}; };
    var rows=L.map(function(d){ var st=ST[d.st], isCur=d.id===s.cur; return {name:d.name,nc:d.st==='missing'?'#5C6878':'#16202E',type:d.type,src:d.src,period:d.period,added:d.added||'Not added',lines:d.lines<0?'':d.lines,status:st[0],tc:st[1],tb:st[2],
      cur:isCur?'true':'false',bg:isCur?'#E7EFF9':'transparent',bar:isCur?'#1B5FAD':'transparent',open:function(){ set({cur:d.id}); }}; });
    var hdr=function(k){ return function(){ set(s.sk===k?{sd:-s.sd}:{sk:k,sd:k==='status'?-1:1}); }; }, ar=function(k){ return s.sk===k?(s.sd>0?'\\u2191':'\\u2193'):''; };
    var d=all.filter(function(x){return x.id===s.cur;})[0]||null, p={acts:[],fields:[],sum:[]};
    var change=function(id,o,msg){ var ov=Object.assign({},s.ov), prev=ov[id]; ov[id]=Object.assign({},ov[id],o); set({ov:ov,note:msg,undo:{id:id,prev:prev}}); };
    var B1={bg:'#1B5FAD',fg:'#FFFFFF',bd:'#1B5FAD'}, B2={bg:'#FFFFFF',fg:'#16202E',bd:'#B9C2CE'}, act=function(label,st,run){ return Object.assign({label:label,run:run},st); };
    var open=act('Open file',B2,function(){ set({note:'In the app, the original file opens in its usual program.',undo:null}); });
    if(d){ var st=ST[d.st], isStmt=d.grp==='stmt'; p={title:d.st==='missing'?d.src+', '+d.period+' statement':d.name,status:st[0],tc:st[1],tb:st[2],hasSum:false,sum:[],acts:[open],
        fields:[{l:'Type',v:d.type},{l:'Account or source',v:d.src},{l:'Period',v:d.period||'None'},{l:'Added',v:d.added||'Not added'},{l:'Stored as',v:d.st==='missing'?'No file':'Encrypted copy, original unchanged'}]};
      if(d.st==='ok'){ p.what='All '+d.lines+' lines were read and they add up to the totals printed on the statement.'; p.todo='Nothing. Its transactions are in the register.'; p.acts=[open,act('Remove',B2,function(){ change(d.id,{st:'missing',name:'No file yet',added:'',lines:-1},d.name+' removed. Its transactions are no longer counted.'); })]; }
      else if(d.st==='bad'){ p.what='The lines read from this statement do not add up to the total it prints, so one line was probably read wrongly. None of its 5 lines are counted in any total.'; p.hasSum=true;
        p.sum=[{l:'Lines added together',v:'$412.18',fw:400},{l:'Total printed on the statement',v:'$421.18',fw:400},{l:'Difference',v:'$9.00',fw:700}]; p.todo='Download a fresh copy from Homestead Depot and add it. A clean PDF usually reads correctly.';
        p.acts=[act('Replace with a new copy',B1,function(){ change(d.id,{st:'ok',lines:6,added:'Feb 20, 2026'},'Store card 1180, Mar 2025 replaced. 6 lines read, $421.18, adds up.'); }),open,act('Remove',B2,function(){ change(d.id,{st:'missing',name:'No file yet',added:'',lines:-1},d.name+' removed.'); })]; }
      else if(d.st==='missing'){ p.what='This account has a statement for every other month, and '+(d.src==='Business card 7723'?'a $618.40 payment to this card on Sep 28 shows that it was used.':'nothing has arrived for this month.'); p.todo='Download the statement from the bank and add it. If the account had no statement that month, say so and it will stop being listed as missing.';
        p.acts=[act('Add the statement',B1,function(){ change(d.id,{st:'ok',name:(d.src==='Business card 7723'?'Card 7723':'Store card 1180')+', '+d.period+'.pdf',lines:d.src==='Business card 7723'?11:4,added:'Feb 20, 2026'},d.src+', '+d.period+' added. It adds up.'); }),act('No statement that month',B2,function(){ change(d.id,{st:'none',name:'None, confirmed by you'},d.src+', '+d.period+' marked as no statement.'); })]; }
      else if(d.st==='unsup'){ p.what='This is a shortcut that points to a Google Sheet. The sheet itself is not in the file, so there is nothing to read. The file is kept, not dropped.'; p.todo='Open the sheet in Google Sheets, choose File, Download, Microsoft Excel (.xlsx), and add that file.';
        p.acts=[act('Add the downloaded copy',B1,function(){ change(d.id,{st:'read',name:'Tax summary.xlsx',type:'Workbook',src:'Downloaded from Google Sheets',lines:38,added:'Feb 20, 2026'},'Tax summary.xlsx added and read.'); }),act('Remove',B2,function(){ change(d.id,{st:'gone'},'Tax summary.gsheet removed.'); })]; }
      else if(d.st==='review'){ p.what='A photo of a paper receipt for $47.60. No card or bank charge matches it, so it is not counted yet.'; p.todo='Say how it was paid in Needs review.'; }
      else if(d.st==='confirm'){ p.what='The form was recognized and its 6 boxes were read. A box value counts only after you confirm it against the page.'; p.todo='Confirm the boxes in Tax forms. 1 of 6 is confirmed.'; }
      else if(d.st==='confirmed'){ p.what='The form was read and you confirmed its figures. Its total matches the 12 StayFinder payouts in the register.'; p.todo='Nothing.'; }
      else if(d.st==='sens'){ p.what='This document holds another person&#39;s tax number. It is kept encrypted and is not read into any total.'; p.todo='Nothing. It is left out of a Google Drive copy unless you choose to include it.'; p.what=p.what.replace('&#39;','\\u2019'); }
      else if(d.st==='none'){ p.what='You confirmed there is no statement for this account and month.'; p.todo='Nothing. If one turns up, add it and this row updates.'; p.acts=[act('There is one after all',B2,function(){ change(d.id,{st:'missing',name:'No file yet'},'Listed as missing again.'); })]; }
      else { p.what='The file was read. '+(d.type==='Prior-year workbook'?'Your 2024 categories and merchant history were learned from it. No 2024 amounts are carried into 2025.':'It supports a figure in the year-end checklist.'); p.todo='Nothing.'; }
    }
    var names=['Card 7723, Aug 2025.pdf','IMG_2207.jpg','Checking 4410, May 2025.pdf','Budget notes.gdoc'];
    var start=function(){ var aug=DOCS.filter(function(x){return x.src==='Business card 7723'&&x.st==='missing';})[0]; var tick=function(n){ if(n>4){ var ov=Object.assign({},self.state.ov); ov[aug.id]={st:'ok',name:'Card 7723, Aug 2025.pdf',lines:11,added:'Feb 20, 2026'};
          self.setState({step:5,ov:ov,extra:[{id:900,name:'IMG_2207.jpg',type:'Receipt photo',src:'Fieldway Market',period:'Dec 5, 2025',added:'Feb 20, 2026',lines:6,st:'read',grp:'receipt',ord:11},{id:901,name:'Budget notes.gdoc',type:'Link file',src:'Google Docs shortcut',period:'',added:'Feb 20, 2026',lines:-1,st:'unsup',grp:'other',ord:12}]}); return; }
        self.setState({step:n}); self.tm=setTimeout(function(){ tick(n+1); },900); }; tick(1); };
    var nf=all.filter(function(x){return x.st!=='missing'&&x.st!=='none';}).length, nm=all.filter(function(x){return x.st==='missing';}).length;
    return { summary:pl(nf,'file')+', '+pl(nm,'expected statement')+' missing',idle:s.step===0,reading:s.step>0&&s.step<5,finished:s.step===5,start:start,dismiss:function(){ set({step:0}); },
      readTitle:'Reading file '+Math.min(s.step,4)+' of 4',readFile:names[Math.min(s.step,4)-1]||'',readW:(Math.min(s.step,4)*25-12)+'%',
      filters:[fl('all','All',cnt.all),fl('att','Needs attention',cnt.att),fl('stmt','Statements',cnt.stmt),fl('receipt','Receipts',cnt.receipt),fl('tax','Tax forms',cnt.tax),fl('other','Other',cnt.other)],
      q:s.q,setQ:function(e){ set({q:e.target.value}); },sortName:hdr('name'),sortPeriod:hdr('period'),sortStatus:hdr('status'),arName:ar('name'),arPeriod:ar('period'),arStatus:ar('status'),
      rows:rows,empty:!L.length,emptyTitle:s.filter==='att'&&!q?'No documents need attention':'No documents match',emptyText:s.filter==='att'&&!q?'Every statement is received and adds up.':'Shorten the search or choose another view.',
      footLabel:pl(L.length,'row')+' shown',footLines:'',p:p,
      hasNote:!!s.note,note:s.note,hideNote:function(){ set({note:'',undo:null}); },undoD:s.undo?'inline-flex':'none',undoNote:function(){ if(!s.undo) return; var ov=Object.assign({},s.ov); if(s.undo.prev) ov[s.undo.id]=s.undo.prev; else delete ov[s.undo.id]; set({ov:ov,note:'',undo:null}); }
    };
  }
}'''
script=script.replace('@0@',js(docs))
write('Documents.dc.html',doc('Documents','documents',content,script,overlays=overlay))
