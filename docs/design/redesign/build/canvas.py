import json,os
SC=[('Main','01 Overview',1100),('Documents','02 Documents',900),('Review','03 Needs review',900),('Transactions','04 Transactions',900),('Detail','05 Transaction detail',900),
('TaxForms','06 Tax forms',900),('Reports','07 Reports',900),('Export','08 Export for accountant',900),('Settings','09 Settings',900),('Setup','10 First-time setup',900)]
c=json.load(open('project/canvas.json'))
order=[]
for i,(f,t,h) in enumerate(SC):
    p=f+'.dc.html'
    if not os.path.exists('project/'+p): continue
    c['boards'][p]={"x":(i%5)*1520,"y":(i//5)*1200,"w":1440,"h":h,"title":t,"expand":"fill","is_interactive":True,"page":"screens"}
    order.append(p)
c['order']=order+["AppBar.dc.html","Nav.dc.html","StatusBar.dc.html"]
c['notes']={"title":{"x":0,"y":-330,"text":"HARVEST app redesign: tax year 2025, invented sample data","kind":"title1","maxW":7520,"page":"screens"},
"how":{"x":-540,"y":0,"w":440,"size":"m","fill":"gray","page":"screens","text":"Linked prototype. Open any screen and press Play. The left navigation and the main buttons move between screens; tables, filters, dialogs and confirmations work within each screen. Each screen keeps its own state, so an answer given on one screen does not change the figures on another. If the canvas toolbar covers the application bar at the top of a screen, use the full-window button at the top right."}}
json.dump(c,open('project/canvas.json','w'),indent=1)
print(order)
