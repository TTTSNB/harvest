import re,subprocess,glob,os,json
d=os.path.dirname(os.path.abspath(__file__))+'/'
for f in sorted(glob.glob(d+'project/*.dc.html')):
    s=open(f).read(); body=s[s.index('<x-dc>'):s.index('</x-dc>')]
    js=re.search(r'<script type="text/x-dc"[^>]*>(.*?)</script>',s,re.S).group(1)
    open(d+'_chk.js','w').write('class DCLogic{constructor(p){this.props=p||{};}setState(o){Object.assign(this.state,o);}}\n'+js+'\nvar c=new Component({});console.log(JSON.stringify(Object.keys(c.renderVals())));')
    keys=set(json.loads(subprocess.run(['node',d+'_chk.js'],capture_output=True,text=True).stdout))
    loops=set(re.findall(r'<sc-for[^>]* as="(\w+)"',body))
    roots=set(m.split('.')[0] for m in re.findall(r'\{\{\s*([\w.$]+)\s*\}\}',body))
    bad=roots-keys-loops-{'true','false','$index'}
    # tag balance for sc-if/sc-for/div
    bal={t:(len(re.findall('<'+t+r'[\s>]',body)),len(re.findall('</'+t+'>',body))) for t in ['sc-if','sc-for','div','span','button','table','tr','td','th','section','select','a','label']}
    ub={t:v for t,v in bal.items() if v[0]!=v[1]}
    print(os.path.basename(f),'missing:',bad or 'none','unbalanced:',ub or 'none')
