from ui import *
import data as D
S=D.S; fm=D.fm
def step(n,name,state,kind,line1,line2,href,linkt):
    return f'''<div style="flex: 1 1 0; min-width: 0; padding: 10px 14px 11px; border-right: 1px solid {LINE}; display: flex; flex-direction: column; gap: 3px">
<div style="display: flex; align-items: center; gap: 8px"><span style="width: 20px; height: 20px; border-radius: 10px; border: 1px solid {LINE2}; font-size: 12px; font-weight: 700; display: flex; align-items: center; justify-content: center; flex: none">{n}</span><span style="font-weight: 700">{name}</span><span style="margin-left: auto">{tag(state,kind)}</span></div>
<div style="font-weight: 600; margin-top: 3px">{line1}</div>
<div style="{SUB}">{line2}</div>
<a href="{href}" style="font-size: 12px; font-weight: 600; margin-top: 2px">{linkt}</a>
</div>'''
process=f'''<section aria-label="Year-end process" style="{PANELS}; display: flex">
{step(1,'Add documents','In progress','warn','57 of 60 statements received','2 missing. 1 received does not add up.','Documents.dc.html','Open Documents')}
{step(2,'Review transactions','In progress','warn',f"{S['nfiled']} of {S['nex']} expense transactions filed",f"{S['nq']} need review, {fm(S['q'])}",'Review.dc.html','Open Needs review')}
{step(3,'Confirm tax forms','In progress','warn','1 of 4 tax forms confirmed','1 to confirm, 2 not yet received','TaxForms.dc.html','Open Tax forms')}
{step(4,'Export for accountant','Not started','neu','No export made for 2025','Workbook and document packet','Export.dc.html','Open Export').replace(f'border-right: 1px solid {LINE};','')}
</section>'''
def fig(label,val,note,last=False):
    return f'''<div style="flex: 1 1 0; min-width: 0; padding: 10px 14px; {'' if last else f'border-right: 1px solid {LINE};'}"><div style="{LABEL}">{label}</div><div style="font-size: 22px; line-height: 30px; font-weight: 700; letter-spacing: -0.01em">{val}</div><div style="{SUB}">{note}</div></div>'''
figs=f'''<section aria-label="Totals to date" style="{PANELS}; display: flex">
{fig('Income received',fm(S['inc']),f"{S['ninc']} deposits, Jan 12 to Dec 27, 2025.")}
{fig('Business expenses filed',fm(S['filed']),f"{S['nfiled']} transactions. Excludes personal spending and transfers.")}
{fig('Not yet filed',fm(S['q']),f"{S['nq']} transactions in Needs review. Not counted in any total.")}
{fig('Reviewed so far',f"{S['pct']}%","Share of the year&#39;s expense amount that is filed.",True)}
</section>'''
# coverage
def ccell(k):
    base=f'padding: 0; border-bottom: 1px solid {LINE}; border-left: 1px solid {LINE}; text-align: center; height: 31px; font-size: 11.5px; font-weight: 700'
    if k=='ok': return f'<td style="{base}"><span role="img" aria-label="Received" style="display: inline-flex; color: {T3}; vertical-align: middle">{ic("check",15)}</span></td>'
    if k=='missing': return f'<td style="{base}; background: {BADBG}; color: {BAD}">Missing</td>'
    if k=='bad': return f'<td style="{base}; background: {BADBG}; color: {BAD}">Error</td>'
    return f'<td style="{base}; background: {NEUBG}; color: {NEU}">None</td>'
BANK=['First Prairie Bank','First Prairie Bank','Homestead Depot','payment app','payment app']
rows=''
for a in range(5):
    rows+=f'<tr><th scope="row" style="{TD}; text-align: left; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">{D.ACC[a]}</th>'+''.join(ccell(D.cov(a,m)) for m in range(12))+'</tr>\n'
cov=f'''<table class="t" style="width: 100%; table-layout: fixed"><thead><tr><th scope="col" style="width: 20.8%; {TH}">Account</th>{''.join(f'<th scope="col" style="width: 6.6%; {TH}; text-align: center; padding: 7px 2px; border-left: 1px solid {LINE}">{m}</th>' for m in D.M)}</tr></thead><tbody>
{rows}</tbody></table>
<div style="display: flex; flex-wrap: wrap; gap: 2px 16px; padding: 7px 12px; border-top: 1px solid {LINE}; {SUB}"><span style="display: inline-flex; align-items: center; gap: 4px">{ic('check',14)}Received and adds up to its printed totals</span><span><b style="color: {BAD}">Missing</b>: expected, not received</span><span><b style="color: {BAD}">Error</b>: does not add up, nothing counted</span><span><b style="color: {INK}">None</b>: you confirmed there is no statement</span></div>'''
coverage=panel('Statement coverage',cov,'60 statement months across 5 accounts, tax year 2025',f'<a href="Documents.dc.html" style="font-size: 12px; font-weight: 600">All documents</a>',style='')
RL=[t for t in D.FILED if t['by']=='Rule' and t['m']>=9]; NR=len(RL); AR=sum(t['a'] for t in RL)
def need(n,title,detail,href,linkt,kind):
    return f'''<div style="display: flex; align-items: center; gap: 10px; padding: 6px 12px; border-bottom: 1px solid {LINE}"><span style="{tagstyle(kind)}; min-width: 22px; text-align: center; flex: none">{n}</span><div style="min-width: 0; flex: 1 1 auto"><div style="font-weight: 600; line-height: 18px">{title}</div><div style="{SUB}; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">{detail}</div></div><a href="{href}" style="font-size: 12px; font-weight: 600; flex: none">{linkt}</a></div>'''
needs=need(S['nq'],'Transactions need review',f"{S['ng']} merchants, {fm(S['q'])}. {S['nst']} with a suggestion.",'Review.dc.html','Review','warn')+need(2,'Statements missing','Business card 7723, Aug. Store card 1180, Nov.','Documents.dc.html','Documents','bad')+need(1,'Statement does not add up','Store card 1180, Mar. $9.00 difference, not counted.','Documents.dc.html','Documents','bad')+need(1,'File cannot be read','Tax summary.gsheet is a link, not a file.','Documents.dc.html','Documents','bad')+need(5,'W-2 boxes to confirm','Alder Falls Clinic. 1 of 6 boxes confirmed.','TaxForms.dc.html','Tax forms','warn')+need(1,'Contractor without a W-9','T. Marsh, $660.00 paid in 2025.','Reports.dc.html','Reports','warn')+need(NR,'Filed by your rules on Feb 3',f'{D.fm(AR)} from the Oct to Dec statements.','Transactions.dc.html','Transactions','info').replace(f'border-bottom: 1px solid {LINE}','border-bottom: 0')
attention=panel('Needs your attention',f'<div>{needs}</div>','6 open items, 1 for information',style='')
tot=S['filed']
crow=[]
for c in D.CATS:
    n,a=D.CAT[c]; p=a*100/tot
    bar=f'<div style="display: flex; align-items: center; gap: 8px; justify-content: flex-end"><div role="img" aria-label="{p:.1f} percent" style="width: 90px; height: 6px; background: {NEUBG}"><div style="width: {p:.1f}%; height: 6px; background: {T2}"></div></div><span style="width: 44px; text-align: right">{p:.1f}%</span></div>'
    crow.append([c,str(n) if n else f'<span style="color: {T3}">0</span>',fm(a) if n else f'<span style="color: {T3}">$0.00</span>',bar])
ctd2=TD.replace('padding: 5px 10px','padding: 3px 10px')
cats=table([('Category',34,'l'),('Transactions',16,'r'),('Amount filed',22,'r'),('Share of filed expenses',28,'r')],crow,['All categories',str(S['nfiled']),fm(tot),'100.0%'],td=ctd2)
cats=panel('Expenses by category',cats,'Filed transactions only. Business share of split bills.',f'<a href="Transactions.dc.html" style="font-size: 12px; font-weight: 600">All transactions</a>',style='')
NW='; white-space: nowrap; overflow: hidden; text-overflow: ellipsis'
forms=table([('Form or schedule',24,'l'),('From',30,'l'),('Status',23,'l'),('Detail',23,'l')],[
['W-2','Alder Falls Clinic',tag('To confirm','warn'),'1 of 6 boxes'],
['1099-K','StayFinder',tag('Confirmed','ok'),'12 payouts'],
['Schedule K-1','Alder Property LLC',tag('Expected','neu'),'March'],
['1099-B','Northmark Funds',tag('Expected','neu'),'February'],
['Donations','3 organizations',tag('Received','ok'),'$425.00'],
['Mileage','Filed purchases',tag('Computed','neu'),f"{S['miles']} miles"],
['W-9s','2 contractors',tag('1 missing','warn'),'1 of 2 on file'],
],td=TD.replace('padding: 5px 10px','padding: 6px 10px')+NW)
forms=panel('Tax forms and schedules',forms,'',f'<a href="TaxForms.dc.html" style="font-size: 12px; font-weight: 600">Tax forms</a>',style='')
content=f'''<div style="padding: 16px 20px 18px; display: flex; flex-direction: column; gap: 12px">
{pagehead('Overview, tax year 2025','Where the 2025 records stand on Feb 20, 2026: documents received, transactions filed, and what still needs you before export.')}
{process}
{figs}
<div style="display: flex; gap: 12px; align-items: flex-start"><div style="flex: 1.6 1 0; min-width: 0; display: flex; flex-direction: column; gap: 12px">{coverage}{cats}</div><div style="flex: 1 1 0; min-width: 0; display: flex; flex-direction: column; gap: 12px">{attention}{forms}</div></div>
</div>'''
write('Main.dc.html',doc('Overview','overview',content,STATIC,h=1100))
