from ui import *
import data as D
content=tpl('''<div style="padding: 16px 20px 0; display: flex; flex-direction: column; gap: 12px; flex: 1 1 auto; min-height: 0">
$HEAD$
<section aria-label="Tax forms for 2025" style="$PANELS$">
<table class="t rows" style="width: 100%; table-layout: fixed"><thead><tr><th scope="col" style="width: 16%; $TH$">Form</th><th scope="col" style="width: 22%; $TH$">From</th><th scope="col" style="width: 16%; $TH$">Received</th><th scope="col" style="width: 16%; $TH$">Status</th><th scope="col" style="width: 30%; $TH$">Boxes confirmed</th></tr></thead><tbody>
<sc-for list="{{ forms }}" as="f" hint-placeholder-count="4"><tr onClick="{{ f.open }}" aria-selected="{{ f.cur }}" style="background-color: {{ f.bg }}"><th scope="row" style="$TD$; text-align: left; font-weight: 600; box-shadow: inset 3px 0 0 {{ f.bar }}">{{ f.form }}</th><td style="$TD$">{{ f.from }}</td><td style="$TD$; color: $T2$">{{ f.recv }}</td><td style="$TD$"><span style="display: inline-block; padding: 0 7px; border-radius: 3px; font-size: 12px; line-height: 20px; font-weight: 600; white-space: nowrap; color: {{ f.tc }}; background: {{ f.tb }}">{{ f.status }}</span></td><td style="$TD$; color: $T2$">{{ f.note }}</td></tr></sc-for>
</tbody></table></section>
<div style="display: flex; gap: 12px; flex: 1 1 auto; min-height: 0; padding-bottom: 14px">
<section aria-label="Form page" style="$PANELS$; flex: 1 1 0; min-width: 0; display: flex; flex-direction: column">
<div style="display: flex; align-items: center; gap: 10px; padding: 8px 12px; border-bottom: 1px solid $LINE$"><h2 style="$H2$">Form page</h2><span style="color: $T2$">{{ file }}</span></div>
<div style="flex: 1 1 auto; min-height: 0; overflow: auto; background: #E3E7EC; padding: 16px; display: flex; justify-content: center; align-items: flex-start">
<sc-if value="{{ hasForm }}" hint-placeholder-val="{{ true }}"><div style="width: 520px; max-width: 100%; box-sizing: border-box; background: #FFFFFF; border: 1px solid $LINE2$; box-shadow: 0 1px 3px rgba(22, 32, 46, 0.12); padding: 18px 20px; font-family: $MONO$; font-size: 11.5px; line-height: 17px">
<div style="display: flex; justify-content: space-between; align-items: baseline; border-bottom: 1.5px solid $INK$; padding-bottom: 6px"><span style="font-size: 14px; font-weight: 600">{{ paper.title }}</span><span style="font-weight: 600">2025</span></div>
<div style="display: flex; gap: 0; border-bottom: 1px solid $INK$"><div style="flex: 1 1 0; padding: 6px 8px 8px 0; border-right: 1px solid $INK$"><div style="font-size: 10px; color: $T2$">{{ paper.l1 }}</div><div>{{ paper.v1 }}</div><div>{{ paper.v1b }}</div></div><div style="flex: 1 1 0; padding: 6px 0 8px 8px"><div style="font-size: 10px; color: $T2$">{{ paper.l2 }}</div><div>{{ paper.v2 }}</div><div>{{ paper.v2b }}</div></div></div>
<div style="display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0; margin-top: 10px; border-top: 1px solid $INK$; border-left: 1px solid $INK$">
<sc-for list="{{ paper.boxes }}" as="b" hint-placeholder-count="6"><button type="button" onClick="{{ b.pick }}" aria-label="{{ b.aria }}" style="all: unset; box-sizing: border-box; cursor: pointer; padding: 5px 8px 7px; border-right: 1px solid $INK$; border-bottom: 1px solid $INK$; background: {{ b.bg }}; font-family: $MONO$; font-size: 11.5px; line-height: 17px"><div style="font-size: 10px; color: $T2$"><b style="color: $INK$">{{ b.n }}</b> {{ b.label }}</div><div style="font-size: 13px; font-weight: 600; text-align: right">{{ b.raw }}</div></button></sc-for>
</div></div></sc-if>
<sc-if value="{{ noForm }}" hint-placeholder-val="{{ false }}"><div style="align-self: center; max-width: 380px; text-align: center; color: $T2$; padding: 40px 0"><div style="font-weight: 700; color: $INK$">{{ emptyTitle }}</div><div>{{ emptyText }}</div><div style="margin-top: 12px"><a href="Documents.dc.html" style="$B2$">Open Documents</a></div></div></sc-if>
</div>
<div style="padding: 7px 12px; border-top: 1px solid $LINE$; $SUB$">{{ pageNote }}</div>
</section>
<section aria-label="Boxes read from the form" style="$PANELS$; flex: 1.15 1 0; min-width: 0; display: flex; flex-direction: column">
<div style="display: flex; align-items: baseline; gap: 10px; padding: 9px 12px; border-bottom: 1px solid $LINE$"><h2 style="$H2$">Boxes read from this form</h2><span style="$SUB$">{{ boxSummary }}</span></div>
<div style="flex: 1 1 auto; min-height: 0; overflow: auto">
<table class="t rows" style="width: 100%; table-layout: fixed"><thead><tr><th scope="col" style="width: 8%; $TH$">Box</th><th scope="col" style="width: 30%; $TH$">Description</th><th scope="col" style="width: 17%; $TH$; text-align: right">Value</th><th scope="col" style="width: 19%; $TH$">Status</th><th scope="col" style="width: 26%; $TH$">Action</th></tr></thead><tbody>
<sc-for list="{{ boxes }}" as="b" hint-placeholder-count="6"><tr onClick="{{ b.pick }}" style="background-color: {{ b.bg }}"><th scope="row" style="$TD$; padding: 7px 10px; text-align: left; font-weight: 700; box-shadow: inset 3px 0 0 {{ b.bar }}">{{ b.n }}</th><td style="$TD$; padding: 7px 10px">{{ b.label }}</td><td style="$TD$; padding: 7px 10px; text-align: right; font-weight: 600">{{ b.val }}</td><td style="$TD$; padding: 7px 10px"><span style="display: inline-block; padding: 0 7px; border-radius: 3px; font-size: 12px; line-height: 20px; font-weight: 600; white-space: nowrap; color: {{ b.tc }}; background: {{ b.tb }}">{{ b.status }}</span></td>
<td onClick="{{ b.stop }}" style="$TD$; padding: 5px 10px"><div style="display: flex; gap: 6px"><button type="button" onClick="{{ b.confirm }}" style="$B1$; height: 26px; padding: 0 10px; display: {{ b.d1 }}">Confirm</button><button type="button" onClick="{{ b.fix }}" style="$B2$; height: 26px; padding: 0 10px; display: {{ b.d1 }}">Correct</button><button type="button" onClick="{{ b.undo }}" style="$B3$; height: 26px; display: {{ b.d2 }}">Undo</button></div></td></tr></sc-for>
</tbody></table>
<sc-if value="{{ noForm }}" hint-placeholder-val="{{ false }}"><div style="padding: 28px 16px; text-align: center; color: $T2$">No boxes to confirm until the form is received.</div></sc-if>
</div>
<div style="padding: 8px 12px; border-top: 1px solid $LINE$; $SUB$">A box value is used in the export only after you confirm it against the page. Unconfirmed boxes are exported as blank. Select a row to highlight its box on the page.</div>
</section>
</div>
</div>''',HEAD=pagehead('Tax forms','Check each tax form against its page. Every box is read for you, and counts only once you confirm or correct it.','<span style="'+SUB+'">{{ headNote }}</span>'))
overlay=tpl('''<sc-if value="{{ dlgOpen }}" hint-placeholder-val="{{ false }}"><div style="$OVER$"><div role="dialog" aria-modal="true" aria-label="Correct a box value" style="$DLG$; width: 400px">
<div><h2 style="margin: 0; font-size: 16px; line-height: 22px; font-weight: 700">{{ d.title }}</h2><div style="$SUB$">{{ d.sub }}</div></div>
<div style="display: flex; flex-direction: column; gap: 3px"><label for="bv" style="$LABEL$">Value printed on the form</label><input id="bv" type="text" inputmode="decimal" value="{{ d.v }}" onChange="{{ setV }}" style="$FIELD$; text-align: right"></div>
<sc-if value="{{ d.hasErr }}" hint-placeholder-val="{{ false }}"><div role="alert" style="color: $BAD$; font-weight: 600">{{ d.err }}</div></sc-if>
<div style="display: flex; justify-content: flex-end; gap: 8px"><button type="button" onClick="{{ closeDlg }}" style="$B2$">Cancel</button><button type="button" onClick="{{ saveDlg }}" style="$B1$">Save and confirm</button></div>
</div></div></sc-if>''')
script=JSFM+'''
var FORMS=[{k:'w2',form:'W-2',from:'Alder Falls Clinic',recv:'Feb 3, 2026',file:'W-2 Alder Falls Clinic.pdf, page 1 of 1',title:'Form W-2  Wage and Tax Statement',l1:'c  Employer name and address',v1:'ALDER FALLS CLINIC',v1b:'210 MILL ROAD, ALDER FALLS',l2:'e  Employee name    a  SSN',v2:'MORGAN ELLIS',v2b:'XXX-XX-4417 (hidden)',
  boxes:[['1','Wages, tips, other compensation',5234000],['2','Federal income tax withheld',581600],['3','Social security wages',5234000],['4','Social security tax withheld',324508],['5','Medicare wages and tips',5234000],['6','Medicare tax withheld',75893]]},
 {k:'k',form:'1099-K',from:'StayFinder',recv:'Feb 3, 2026',file:'1099-K StayFinder.pdf, page 1 of 1',title:'Form 1099-K  Payment Card and Third Party Network Transactions',l1:'Filer name',v1:'STAYFINDER PAYMENTS INC',v1b:'',l2:'Payee name    TIN',v2:'MORGAN ELLIS',v2b:'XXX-XX-4417 (hidden)',
  boxes:[['1a','Gross amount of payment transactions',4623000],['3','Number of payment transactions',12],['4','Federal income tax withheld',0]]},
 {k:'k1',form:'Schedule K-1',from:'Alder Property LLC',recv:'Not received',exp:'Usually arrives in March',boxes:[]},
 {k:'comp',form:'1099-B',from:'Northmark Funds',recv:'Not received',exp:'Usually arrives in mid February',boxes:[]}];
class Component extends DCLogic {
  constructor(p){ super(p); this.state={conf:{'w2-1':{by:'c'},'k-1a':{by:'c'},'k-3':{by:'c'},'k-4':{by:'c'}},cur:'w2',box:'2',dlg:null}; }
  renderVals(){ var self=this, s=this.state, set=function(o){ self.setState(o); };
    var nconf=function(f){ return f.boxes.filter(function(b){ return s.conf[f.k+'-'+b[0]]; }).length; };
    var fval=function(f,b){ var c=s.conf[f.k+'-'+b[0]], v=c&&c.v!==undefined?c.v:b[2]; return b[0]==='3'&&f.k==='k'?String(v):fm(v); };
    var forms=FORMS.map(function(f){ var n=nconf(f), all=f.boxes.length, isCur=f.k===s.cur, st=!all?['Expected','#465366','#ECEFF3']:n===all?['Confirmed','#1D6843','#E4F1EA']:['To confirm','#8A4F00','#FBEFD9'];
      return {form:f.form,from:f.from,recv:f.recv,status:st[0],tc:st[1],tb:st[2],note:all?n+' of '+all+' boxes confirmed':f.exp,cur:isCur?'true':'false',bg:isCur?'#E7EFF9':'transparent',bar:isCur?'#1B5FAD':'transparent',open:function(){ set({cur:f.k,box:f.boxes.length?f.boxes[0][0]:''}); }}; });
    var f=FORMS.filter(function(x){return x.k===s.cur;})[0], has=f.boxes.length>0;
    var up=function(key,val){ var c=Object.assign({},s.conf); if(val) c[key]=val; else delete c[key]; return c; };
    var boxes=f.boxes.map(function(b){ var key=f.k+'-'+b[0], c=s.conf[key], isCur=b[0]===s.box, st=!c?['To confirm','#8A4F00','#FBEFD9']:c.by==='x'?['Corrected by you','#1D6843','#E4F1EA']:['Confirmed','#1D6843','#E4F1EA'];
      return {n:b[0],label:b[1],val:fval(f,b),raw:(b[0]==='3'&&f.k==='k')?String(b[2]):fm(b[2]).slice(1),status:st[0],tc:st[1],tb:st[2],bg:isCur?'#FFF4CF':'transparent',bar:isCur?'#C28A00':'transparent',aria:'Box '+b[0]+', '+b[1],
        d1:c?'none':'inline-flex',d2:c?'inline-flex':'none',pick:function(){ set({box:b[0]}); },stop:function(e){ e.stopPropagation(); },
        confirm:function(){ set({conf:up(key,{by:'c'}),box:b[0]}); },undo:function(){ set({conf:up(key,null),box:b[0]}); },
        fix:function(){ set({box:b[0],dlg:{key:key,n:b[0],label:b[1],read:b[2],v:(b[2]/100).toFixed(2),err:''}}); }}; });
    var d=s.dlg, tot=FORMS.reduce(function(a,x){return a+(x.boxes.length&&nconf(x)===x.boxes.length?1:0);},0);
    return { forms:forms,headNote:tot+' of 4 forms confirmed, 2 not yet received',file:has?f.file:'No file',hasForm:has,noForm:!has,
      paper:has?{title:f.title,l1:f.l1,v1:f.v1,v1b:f.v1b,l2:f.l2,v2:f.v2,v2b:f.v2b,boxes:boxes}:{boxes:[]},boxes:boxes,
      emptyTitle:f.form+' has not been received',emptyText:(f.exp||'')+'. When it arrives, add it in Documents and its boxes will be listed here to confirm.',
      pageNote:has?'Shown as read from the PDF. Identity numbers are hidden on screen and kept encrypted.':'Expected because '+f.from+' sent this form for 2024.',
      boxSummary:has?nconf(f)+' of '+f.boxes.length+' confirmed':'Form not received',
      dlgOpen:!!d,d:d?{title:'Correct box '+d.n+', '+d.label,sub:'Read from the form as '+fm(d.read)+'. Enter the value printed on the page.',v:d.v,err:d.err,hasErr:!!d.err}:{},
      setV:function(e){ set({dlg:Object.assign({},s.dlg,{v:e.target.value,err:''})}); },closeDlg:function(){ set({dlg:null}); },
      saveDlg:function(){ var v=Math.round(parseFloat(String(d.v).replace(/[$,\\s]/g,''))*100); if(!isFinite(v)||v<0) return set({dlg:Object.assign({},d,{err:'Enter the value as a number, like 5816.00.'})}); set({conf:up(d.key,v===d.read?{by:'c'}:{by:'x',v:v}),dlg:null}); }
    };
  }
}'''
write('TaxForms.dc.html',doc('Tax forms','taxforms',content,script,overlays=overlay))
