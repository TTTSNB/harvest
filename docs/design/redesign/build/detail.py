from ui import *
import data as D
L=[t for t in D.T if t['acc']==1 and t['m']==11]
tot=sum(t['a'] for t in L); prev=sum(t['a'] for t in D.T if t['acc']==1 and t['m']==10)
cur=next(t for t in L if t['who']=='Fieldway Market'); ln=L.index(cur)+1
ptd=f'padding: 4px 8px; border-bottom: 1px solid #E4E4DE; font-family: {MONO}; font-size: 12px; line-height: 18px'
rows=''
for t in L:
    h=t is cur; bg='; background: #FFE9A8; font-weight: 600' if h else ''
    rows+=f'<tr><td style="{ptd}{bg}">{D.M[t["m"]]} {t["d"]:02d}</td><th scope="row" style="{ptd}{bg}; text-align: left; font-weight: {600 if h else 400}">{t["who"].upper()}</th><td style="{ptd}{bg}; text-align: right">{D.fm(t["a"])[1:]}</td></tr>\n'
pth=f'padding: 5px 8px; border-bottom: 1.5px solid #16202E; font-family: {MONO}; font-size: 11.5px; text-align: left; font-weight: 600'
paper=f'''<div style="width: 600px; max-width: 100%; box-sizing: border-box; background: #FFFFFF; border: 1px solid {LINE2}; box-shadow: 0 1px 3px rgba(22, 32, 46, 0.12); padding: 28px 34px 26px; color: #16202E; position: relative">
<div style="display: flex; justify-content: space-between; align-items: flex-start; font-family: {MONO}; font-size: 12px; line-height: 18px"><div><div style="font-size: 15px; font-weight: 600; letter-spacing: 0.04em">FIRST PRAIRIE BANK</div><div>Business card statement</div><div>Account ending 7723</div></div><div style="text-align: right"><div>Statement period</div><div>Dec 01, 2025 to Dec 31, 2025</div><div>Page 2 of 3</div></div></div>
<div style="font-family: {MONO}; font-size: 12px; font-weight: 600; margin: 18px 0 4px">PURCHASES AND CHARGES</div>
<table class="t" style="width: 100%; table-layout: fixed"><thead><tr><th scope="col" style="width: 16%; {pth}">Date</th><th scope="col" style="width: 60%; {pth}">Description</th><th scope="col" style="width: 24%; {pth}; text-align: right">Amount</th></tr></thead><tbody>
{rows}</tbody><tfoot><tr><td style="{ptd}; border-bottom: 0; border-top: 1.5px solid #16202E"><br></td><td style="{ptd}; border-bottom: 0; border-top: 1.5px solid #16202E; font-weight: 600">TOTAL PURCHASES THIS PERIOD</td><td style="{ptd}; border-bottom: 0; border-top: 1.5px solid #16202E; text-align: right; font-weight: 600">{D.fm(tot)[1:]}</td></tr></tfoot></table>
<div style="font-family: {MONO}; font-size: 11.5px; line-height: 18px; color: #465366; margin-top: 16px">PAYMENT RECEIVED DEC 28 &nbsp; {D.fm(prev)[1:]} CR<br>Continued on page 3: interest, fees and account summary.</div>
</div>'''
content=tpl('''<div style="padding: 14px 20px 0; display: flex; flex-direction: column; gap: 12px; flex: 1 1 auto; min-height: 0">
<header style="display: flex; align-items: flex-end; justify-content: space-between; gap: 24px"><div style="min-width: 0"><div style="display: flex; align-items: center; gap: 6px; font-size: 12px; font-weight: 600"><a href="Transactions.dc.html" style="display: inline-flex; align-items: center; gap: 3px">$ILEFT$Transactions</a><span style="color: $T3$">/ Transaction detail</span></div>
<h1 style="margin: 2px 0 0; font-size: 20px; line-height: 26px; font-weight: 700; letter-spacing: -0.01em">Fieldway Market, {{ amt }} <span style="font-size: 13px; font-weight: 500; color: $T2$; letter-spacing: 0">Dec 5, 2025, Business card 7723</span></h1>
<p style="margin: 2px 0 0; font-size: 13px; line-height: 19px; color: $T2$">One transaction, the statement page it was read from, and every change made to it. The original document is never altered.</p></div>
</header>
<div style="display: flex; gap: 12px; flex: 1 1 auto; min-height: 0; padding-bottom: 14px">
<section aria-label="Source document" style="$PANELS$; flex: 1 1 auto; min-width: 0; display: flex; flex-direction: column">
<div style="display: flex; align-items: center; gap: 10px; padding: 7px 12px; border-bottom: 1px solid $LINE$"><h2 style="$H2$">Source document</h2><span style="display: inline-flex; align-items: center; gap: 5px; color: $T2$">$IPAGE$Card 7723, Dec 2025.pdf</span><span style="$TAGOK$">Read, adds up</span>
<span style="margin-left: auto; display: flex; align-items: center; gap: 6px"><button type="button" aria-label="Previous page" style="$B2$; height: 26px; padding: 0 5px">$ILEFT$</button><span style="font-weight: 600">Page 2 of 3</span><button type="button" aria-label="Next page" style="$B2$; height: 26px; padding: 0 5px">$IRIGHT$</button><button type="button" onClick="{{ openFile }}" style="$B2$; height: 26px; margin-left: 6px">Open original file</button></span></div>
<div style="flex: 1 1 auto; min-height: 0; overflow: auto; background: #E3E7EC; padding: 18px; display: flex; justify-content: center; align-items: flex-start">$PAPER$</div>
<div style="display: flex; gap: 18px; padding: 7px 12px; border-top: 1px solid $LINE$; $SUB$"><span style="white-space: nowrap"><b style="color: $INK$">Highlighted:</b> line $LN$ of 12</span><span style="white-space: nowrap">Added Feb 3, 2026 from the inbox folder</span><span style="white-space: nowrap">12 lines total $TOT$, equal to the printed total</span></div>
</section>
<aside aria-label="Recorded values and history" style="flex: none; width: 420px; display: flex; flex-direction: column; gap: 12px; min-height: 0; overflow: auto">
<section style="$PANELS$">
<div style="display: flex; align-items: center; justify-content: space-between; padding: 9px 14px; border-bottom: 1px solid $LINE$"><h2 style="$H2$">Recorded values</h2><span style="display: inline-block; padding: 0 7px; border-radius: 3px; font-size: 12px; line-height: 20px; font-weight: 600; color: {{ st.c }}; background: {{ st.b }}">{{ st.t }}</span></div>
<div style="padding: 4px 14px 12px">
<sc-for list="{{ fields }}" as="f" hint-placeholder-count="8"><div style="display: flex; justify-content: space-between; gap: 12px; padding: 5px 0; border-bottom: 1px solid #EEF1F4"><span style="color: $T2$; flex: none">{{ f.l }}</span><span style="font-weight: 600; text-align: right">{{ f.v }}</span></div></sc-for>
<div style="display: flex; gap: 8px; margin-top: 12px; flex-wrap: wrap"><button type="button" onClick="{{ openEdit }}" style="$B1$">Change</button><button type="button" onClick="{{ openSplit }}" style="$B2$">{{ splitLabel }}</button><button type="button" onClick="{{ toReview }}" style="$B2$; display: {{ reviewD }}">Send to Needs review</button></div>
<div style="$SUB$; margin-top: 8px">A change needs a reason. The value read from the statement is kept beside it.</div>
</div></section>
<section style="$PANELS$">
<div style="display: flex; align-items: baseline; gap: 10px; padding: 9px 14px; border-bottom: 1px solid $LINE$"><h2 style="$H2$">History</h2><span style="$SUB$">Newest first. Your changes can be undone one at a time.</span></div>
<div>
<sc-for list="{{ hist }}" as="h" hint-placeholder-count="2"><div style="display: flex; gap: 10px; padding: 8px 14px; border-bottom: 1px solid $LINE$"><div style="flex: 1 1 auto; min-width: 0"><div style="font-weight: 600; line-height: 18px">{{ h.t }}</div><div style="$SUB$">{{ h.d }}</div></div><button type="button" onClick="{{ h.undo }}" style="$B2$; height: 26px; flex: none; display: {{ h.ud }}">Undo</button></div></sc-for>
</div></section>
</aside>
</div>
</div>''',PAPER=paper,ILEFT=ic('left',14),IRIGHT=ic('right',14),IPAGE=ic('page',15),TAGOK=tagstyle('ok'),LN=ln,TOT=D.fm(tot))
overlay=tpl('''<sc-if value="{{ dlgOpen }}" hint-placeholder-val="{{ false }}"><div style="$OVER$"><div role="dialog" aria-modal="true" aria-label="{{ d.title }}" style="$DLG$">
<div><h2 style="margin: 0; font-size: 16px; line-height: 22px; font-weight: 700">{{ d.title }}</h2><div style="$SUB$">{{ d.sub }}</div></div>
<sc-if value="{{ d.isEdit }}" hint-placeholder-val="{{ true }}"><div style="display: flex; gap: 10px"><div style="flex: 1 1 0; display: flex; flex-direction: column; gap: 3px"><label for="ea" style="$LABEL$">Recorded amount</label><input id="ea" type="text" inputmode="decimal" value="{{ d.amt }}" onChange="{{ setAmt }}" style="$FIELD$; text-align: right"></div><div style="flex: 1.6 1 0; display: flex; flex-direction: column; gap: 3px"><label for="ec" style="$LABEL$">Category</label><select id="ec" value="{{ d.cat }}" onChange="{{ setCat }}" style="$FIELD$"><sc-for list="{{ opts }}" as="o" hint-placeholder-count="11"><option value="{{ o }}">{{ o }}</option></sc-for></select></div></div></sc-if>
<sc-if value="{{ d.isSplit }}" hint-placeholder-val="{{ false }}"><div style="display: flex; flex-direction: column; gap: 8px"><div style="display: flex; flex-direction: column; gap: 3px"><label for="es" style="$LABEL$">Business share, percent</label><input id="es" type="text" inputmode="decimal" value="{{ d.share }}" onChange="{{ setShare }}" style="$FIELD$; text-align: right; width: 120px"></div><div style="padding: 8px 10px; background: #F7F8FA; border: 1px solid $LINE$; font-weight: 600">{{ d.line }}</div></div></sc-if>
<div style="display: flex; flex-direction: column; gap: 3px"><label for="ew" style="$LABEL$">Reason (shown in history and to your accountant)</label><input id="ew" type="text" value="{{ d.why }}" onChange="{{ setWhy }}" placeholder="For example: half of this order was personal groceries" style="$FIELD$"></div>
<sc-if value="{{ d.hasErr }}" hint-placeholder-val="{{ false }}"><div role="alert" style="color: $BAD$; font-weight: 600">{{ d.err }}</div></sc-if>
<div style="display: flex; justify-content: flex-end; gap: 8px"><button type="button" onClick="{{ closeDlg }}" style="$B2$">Cancel</button><button type="button" onClick="{{ save }}" style="$B1$">Save change</button></div>
</div></div></sc-if>
<sc-if value="{{ hasNote }}" hint-placeholder-val="{{ false }}"><div role="status" style="position: absolute; left: 244px; bottom: 40px; display: flex; align-items: center; gap: 10px; padding: 8px 12px; background: $INK$; color: #FFFFFF; border-radius: 4px; z-index: 10"><span>{{ note }}</span><button type="button" onClick="{{ hideNote }}" style="$BTN$; height: 24px; background: transparent; color: #FFFFFF; border: 1px solid #8A95A5">Dismiss</button></div></sc-if>''')
script=JSFM+'''
var CATS=@0@, ORIG=@1@;
class Component extends DCLogic {
  constructor(p){ super(p); this.state={v:ORIG,cat:'Guest experience',by:'Rule',biz:null,changes:[],dlg:null,note:''}; }
  renderVals(){ var self=this, s=this.state, set=function(o){ self.setState(o); };
    var counted=s.cat==='Personal'||s.cat===''?0:(s.biz===null?s.v:s.biz), un=s.cat==='';
    var fields=[{l:'Date',v:'Dec 5, 2025'},{l:'Merchant',v:'Fieldway Market'},{l:'Account',v:'Business card 7723'},{l:'Amount read from statement',v:fm(ORIG)},{l:'Recorded amount',v:fm(s.v)+(s.v!==ORIG?' (changed by you)':'')},
      {l:'Category',v:un?'Not filed, in Needs review':s.cat},{l:'Counted as business expense',v:un?'Not yet':fm(counted)+(s.biz!==null?' ('+Math.round(100*s.biz/s.v)+'% share)':'')},
      {l:'Filed by',v:un?'Not filed':s.by==='Rule'?'Rule: always Guest experience':'You'},{l:'Tax-form line for accountant',v:un||s.cat==='Personal'?'None':'Schedule E, line 15 (suggested)'}];
    var st=un?{t:'Needs review',c:'#8A4F00',b:'#FBEFD9'}:s.by==='Rule'?{t:'Filed by a rule',c:'#134680',b:'#E7EFF9'}:{t:'Filed by you',c:'#1D6843',b:'#E4F1EA'};
    var last=s.changes.length-1;
    var hist=s.changes.map(function(c,i){ return {t:c.t,d:'Today, 2:14 PM. Reason: '+c.why,ud:i===last?'inline-flex':'none',undo:function(){ set(Object.assign({},c.prev,{changes:s.changes.slice(0,-1)})); }}; }).reverse();
    hist.push({t:'Filed under Guest experience by a rule',d:'Feb 3, 2026, 9:41 AM. Rule "Fieldway Market: always Guest experience", created by you on Mar 14, 2025.',ud:'none',undo:null});
    hist.push({t:'Read from Card 7723, Dec 2025.pdf, page 2, line @2@: '+fm(ORIG),d:'Feb 3, 2026, 9:41 AM. The statement adds up to its printed total of @3@.',ud:'none',undo:null});
    var d=s.dlg, dv=null;
    if(d){ var sh=parseFloat(d.share), okS=isFinite(sh)&&sh>=0&&sh<=100, b=Math.round(s.v*sh/100);
      dv={title:d.k==='edit'?'Change this transaction':'Split between business and personal',sub:'Fieldway Market, Dec 5, 2025. The statement says '+fm(ORIG)+'.',isEdit:d.k==='edit',isSplit:d.k==='split',amt:d.amt,cat:d.cat,share:d.share,why:d.why,err:d.err||'',hasErr:!!d.err,
        line:okS?'Business '+fm(b)+' + personal '+fm(s.v-b)+' = '+fm(s.v):'Enter a percentage from 0 to 100',okS:okS,b:b}; }
    var up=function(k){ return function(e){ var o=Object.assign({},s.dlg); o[k]=e.target.value; o.err=''; set({dlg:o}); }; };
    var prev={v:s.v,cat:s.cat,by:s.by,biz:s.biz};
    return { amt:fm(s.v),fields:fields,st:st,hist:hist,splitLabel:s.biz===null?'Split':'Change split',reviewD:un?'none':'inline-flex',opts:CATS.concat(['Personal']),
      openEdit:function(){ set({dlg:{k:'edit',amt:(s.v/100).toFixed(2),cat:s.cat||CATS[0],why:'',share:'50'}}); },
      openSplit:function(){ set({dlg:{k:'split',amt:'',cat:s.cat,why:'',share:s.biz===null?'50':String(Math.round(100*s.biz/s.v))}}); },
      toReview:function(){ set({cat:'',by:'',biz:null,changes:s.changes.concat([{t:'Sent back to Needs review',why:'Rule filing not accepted for this transaction',prev:prev}])}); },
      dlgOpen:!!d,d:dv||{},setAmt:up('amt'),setCat:up('cat'),setShare:up('share'),setWhy:up('why'),closeDlg:function(){ set({dlg:null}); },
      save:function(){ var o=Object.assign({},s.dlg); if(!o.why.trim()){ o.err='Enter a reason for the change.'; return set({dlg:o}); }
        if(o.k==='edit'){ var v=Math.round(parseFloat(String(o.amt).replace(/[$,\\s]/g,''))*100); if(!isFinite(v)||v<=0){ o.err='Enter the amount as a number above zero, like 84.99.'; return set({dlg:o}); }
          if(v===s.v&&o.cat===s.cat){ o.err='Nothing was changed.'; return set({dlg:o}); }
          var parts=[]; if(v!==s.v) parts.push('Amount changed from '+fm(s.v)+' to '+fm(v)); if(o.cat!==s.cat) parts.push('Category changed from '+(s.cat||'not filed')+' to '+o.cat);
          set({v:v,cat:o.cat,by:'You',biz:o.cat==='Personal'?null:(s.biz===null?null:Math.round(s.biz*v/s.v)),dlg:null,changes:s.changes.concat([{t:parts.join('. '),why:o.why.trim(),prev:prev}])}); }
        else { if(!dv.okS){ o.err='Enter a percentage from 0 to 100.'; return set({dlg:o}); }
          set({biz:dv.b,by:'You',cat:s.cat||'Guest experience',dlg:null,changes:s.changes.concat([{t:'Split: '+fm(dv.b)+' business, '+fm(s.v-dv.b)+' personal',why:o.why.trim(),prev:prev}])}); } },
      openFile:function(){ set({note:'In the app, the original PDF opens in your PDF viewer.'}); },hasNote:!!s.note,note:s.note,hideNote:function(){ set({note:''}); }
    };
  }
}'''
for i,v in enumerate([js(D.CATS),str(cur['a']),str(ln),D.fm(tot)]): script=script.replace('@%d@'%i,v)
write('Detail.dc.html',doc('Transaction detail','transactions',content,script,overlays=overlay))
print(ln,D.fm(tot),D.fm(prev))
