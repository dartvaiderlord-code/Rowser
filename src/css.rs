//! Small, intentionally incomplete CSS engine (no JS or external browser engine).
use super::{Node,Dom,geometry::{self,Track}};
use std::collections::HashMap;
use std::sync::Arc;
#[derive(Debug,Clone,PartialEq)]
pub struct Style{
    pub size:f32,pub bold:bool,pub italic:bool,pub color:Option<[u8;3]>,pub background:Option<[u8;3]>,
    pub display:Option<String>,pub hidden:bool,pub width:Option<f32>,pub height:Option<f32>,pub align:Option<String>,pub margin_top:f32,pub margin_bottom:f32,pub padding:f32,pub flex_row:bool,pub grid_cols:usize,pub no_marker:bool,pub border_width:f32,pub border_color:Option<[u8;3]>,pub radius:f32,pub max_width:Option<f32>,pub width_percent:Option<f32>,pub margin_left:f32,pub margin_right:f32,pub gap:f32,pub preserve_space:bool,pub variables:Arc<HashMap<String,String>>,pub grid_tracks:Vec<Track>,pub flex_grow:f32,pub row_gap:f32,pub padding_edges:Option<[f32;4]>,pub margin_auto_left:bool,pub margin_auto_right:bool,pub border_box:bool,pub min_width:Option<f32>,pub max_width_percent:Option<f32>
}
impl Default for Style{fn default()->Self{Self{size:16.,bold:false,italic:false,color:None,background:None,display:None,hidden:false,width:None,height:None,align:None,margin_top:0.,margin_bottom:0.,padding:0.,flex_row:false,grid_cols:0,no_marker:false,border_width:0.,border_color:None,radius:0.,max_width:None,width_percent:None,margin_left:0.,margin_right:0.,gap:0.,preserve_space:false,variables:Arc::new(HashMap::new()),grid_tracks:vec![],flex_grow:0.,row_gap:0.,padding_edges:None,margin_auto_left:false,margin_auto_right:false,border_box:false,min_width:None,max_width_percent:None}}}
pub struct Rule{selector:Option<CompiledSelector>,body:String,specificity:u32}
struct CompiledSelector{parts:Vec<String>,comb:Vec<char>}
fn color(s:&str)->Option<[u8;3]>{
    let s=s.trim().to_ascii_lowercase();
    if let Some(h)=s.strip_prefix('#'){
        if !h.is_ascii(){return None}
        return match h.len(){3=>Some([u8::from_str_radix(&h[0..1],16).ok()?*17,u8::from_str_radix(&h[1..2],16).ok()?*17,u8::from_str_radix(&h[2..3],16).ok()?*17]),
            6=>Some([u8::from_str_radix(&h[0..2],16).ok()?,u8::from_str_radix(&h[2..4],16).ok()?,u8::from_str_radix(&h[4..6],16).ok()?]),_=>None}
    }
    if let Some(rgb)=s.strip_prefix("rgb(").and_then(|x|x.strip_suffix(')')){
        let v:Vec<_>=rgb.split(',').map(|x|x.trim().parse::<u8>()).collect();if v.len()==3{return Some([v[0].as_ref().ok().copied()?,v[1].as_ref().ok().copied()?,v[2].as_ref().ok().copied()?])}
    }
    Some(match s.as_str(){"black"=>[0,0,0],"white"=>[255,255,255],"red"=>[255,0,0],"green"=>[0,128,0],"blue"=>[0,0,255],"gray"|"grey"=>[128,128,128],"yellow"=>[255,255,0],"orange"=>[255,165,0],_=>return None})
}
fn px(s:&str)->Option<f32>{
    let n=s.trim().strip_suffix("px").unwrap_or(s.trim()).parse::<f32>().ok()?;
    if n.is_finite()&&n>=0.{Some(n.min(2000.))}else{None}
}
fn expand_vars(input:&str,vars:&HashMap<String,String>,depth:usize,stack:&mut Vec<String>)->Option<String>{
    if depth>8||input.len()>2048{return None}
    let mut rest=input;let mut out=String::new();
    while let Some(i)=rest.find("var("){
        out.push_str(&rest[..i]);let tail=&rest[i+4..];let mut nesting=1;let mut end=None;let mut comma=None;
        for (j,ch) in tail.char_indices(){match ch{'('=>nesting+=1,')'=>{nesting-=1;if nesting==0{end=Some(j);break}},',' if nesting==1&&comma.is_none()=>comma=Some(j),_=>{}}}
        let end=end?;let name=tail[..comma.unwrap_or(end)].trim();
        if !name.starts_with("--"){return None}
        let found=if stack.iter().any(|s|s==name){None}else{stack.push(name.into());let v=vars.get(name).and_then(|v|expand_vars(v,vars,depth+1,stack));stack.pop();v};
        let value=found.or_else(||comma.and_then(|k|expand_vars(tail[k+1..end].trim(),vars,depth+1,stack)))?;
        out.push_str(&value);if out.len()>2048{return None}rest=&tail[end+1..];
    }
    out.push_str(rest);if out.len()>2048{None}else{Some(out)}
}
fn sides<T:Copy>(values:&[T])->Option<[T;4]>{
    match values{[a]=>Some([*a;4]),[a,b]=>Some([*a,*b,*a,*b]),[a,b,c]=>Some([*a,*b,*c,*b]),[a,b,c,d]=>Some([*a,*b,*c,*d]),_=>None}
}
fn percent(s:&str)->Option<f32>{s.strip_suffix('%')?.parse::<f32>().ok().filter(|n|n.is_finite()&&*n>=0.).map(|n|n.min(100.))}
pub fn declarations(body:&str,st:&mut Style){
    for part in body.split(';'){
        let Some((k,v))=part.split_once(':') else{continue};
        let key=k.trim().to_ascii_lowercase();if key.starts_with("--"){continue}let raw=v.trim().trim_end_matches("!important").trim();let expanded=if raw.contains("var("){let Some(v)=expand_vars(raw,&st.variables,0,&mut vec![])else{continue};v}else{raw.to_owned()};let val=expanded.to_ascii_lowercase();
        match key.as_str(){
            "white-space"=>st.preserve_space=matches!(val.as_str(),"pre"|"pre-wrap"|"break-spaces"),
            "color"=>if let Some(c)=color(&val){st.color=Some(c)},
            "background"|"background-color"=>if let Some(c)=color(&val){st.background=Some(c)}else if val=="transparent"{st.background=None},
            "font-size"=>{let n=if let Some(v)=val.strip_suffix("rem"){v.parse::<f32>().ok().map(|v|v*16.)}else if let Some(v)=val.strip_suffix("em"){v.parse::<f32>().ok().map(|v|v*st.size)}else if let Some(v)=val.strip_suffix("%"){v.parse::<f32>().ok().map(|v|v*st.size/100.)}else{px(&val)};if let Some(n)=n.filter(|n|n.is_finite()){st.size=n.clamp(8.,80.)}},
            "font-weight"=>st.bold=val=="bold"||val=="bolder"||val.parse::<u16>().is_ok_and(|n|n>=600),
            "font-style"=>st.italic=val=="italic"||val=="oblique",
            "display"=>st.display=Some(val),
            "visibility"=>st.hidden=val=="hidden"||val=="collapse",
            "width"=>{st.width=px(&val);st.width_percent=val.strip_suffix('%').and_then(|v|v.parse::<f32>().ok()).filter(|v|v.is_finite()).map(|v|v.clamp(1.,100.));},
            "height"=>st.height=px(&val),
            "max-width"=>{if val=="none"{st.max_width=None;st.max_width_percent=None;}else if let Some(n)=px(&val){st.max_width=Some(n);st.max_width_percent=None;}else if let Some(n)=percent(&val){st.max_width=None;st.max_width_percent=Some(n);}},
            "min-width"=>if let Some(n)=px(&val){st.min_width=Some(n)},
            "box-sizing"=>if matches!(val.as_str(),"border-box"|"content-box"){st.border_box=val=="border-box"},
            "border-radius"=>if let Some(n)=val.split_whitespace().next().and_then(px){st.radius=n.min(40.)},
            "border-width"=>if let Some(n)=val.split_whitespace().next().and_then(px){st.border_width=n.min(8.)},
            "border-color"=>st.border_color=color(&val),
            "border-style"=>if val=="none"||val=="hidden"{st.border_width=0.}else if st.border_width==0.{st.border_width=1.},
            "border"=>{if val=="none"||val=="0"{st.border_width=0.}else{for v in val.split_whitespace(){if let Some(n)=px(v){st.border_width=n.min(8.)}else if let Some(c)=color(v){st.border_color=Some(c)}else if v=="solid"&&st.border_width==0.{st.border_width=1.}}}},
            "gap"=>{let v:Vec<_>=val.split_whitespace().map(px).collect::<Option<Vec<_>>>().unwrap_or_default();if v.len()==1||v.len()==2{st.row_gap=v[0].min(32.);st.gap=v.get(1).copied().unwrap_or(v[0]).min(32.);}},
            "column-gap"=>if let Some(n)=px(&val){st.gap=n.min(32.)},
            "row-gap"=>if let Some(n)=px(&val){st.row_gap=n.min(32.)},
            "margin-left"=>{if val=="auto"{st.margin_auto_left=true;st.margin_left=0.}else if let Some(n)=px(&val){st.margin_auto_left=false;st.margin_left=n.min(60.)}},
            "margin-right"=>{if val=="auto"{st.margin_auto_right=true;st.margin_right=0.}else if let Some(n)=px(&val){st.margin_auto_right=false;st.margin_right=n.min(60.)}},
            "text-align"=>if matches!(val.as_str(),"left"|"center"|"right"|"start"|"end"){st.align=Some(val)},
            "padding"=>{let v:Vec<_>=val.split_whitespace().map(px).collect::<Option<Vec<_>>>().unwrap_or_default();if let Some(a)=sides(&v){st.padding=a[0].min(40.);st.padding_edges=Some(a.map(|n|n.min(40.)));}},
            "padding-top"|"padding-right"|"padding-bottom"|"padding-left"=>if let Some(n)=px(&val){let mut a=st.padding_edges.unwrap_or([st.padding;4]);let i=match key.as_str(){"padding-top"=>0,"padding-right"=>1,"padding-bottom"=>2,_=>3};a[i]=n.min(40.);st.padding_edges=Some(a);},
            "list-style"|"list-style-type"=>st.no_marker=val=="none",
            "flex-direction"=>st.flex_row=matches!(val.as_str(),"row"|"row-reverse"),
            "grid-template-columns"=>if let Some(t)=geometry::tracks(&val){st.grid_cols=t.len();st.grid_tracks=t;}else if val=="none"{st.grid_cols=0;st.grid_tracks.clear();},
            "flex-grow"|"flex"=>if let Some(n)=val.split_whitespace().next().and_then(|v|v.parse::<f32>().ok()).filter(|v|v.is_finite()&&*v>=0.){st.flex_grow=n.min(100.);},
            "margin-top"=>if let Some(n)=px(&val){st.margin_top=n.min(60.)},
            "margin-bottom"=>if let Some(n)=px(&val){st.margin_bottom=n.min(60.)},
            "margin"=>{let v:Vec<_>=val.split_whitespace().map(|s|if s=="auto"{Some((0.,true))}else{px(s).map(|n|(n.min(60.),false))}).collect::<Option<Vec<_>>>().unwrap_or_default();if let Some(a)=sides(&v){st.margin_top=a[0].0;st.margin_right=a[1].0;st.margin_bottom=a[2].0;st.margin_left=a[3].0;st.margin_auto_right=a[1].1;st.margin_auto_left=a[3].1;}},

            _=>{}
        }
    }
}
fn valid(s:&str)->bool{!s.is_empty()&&s.len()<=256}
fn media_ok(s:&str,width:f32)->bool{
    s.split(',').any(|query|{
        let query=query.trim().to_ascii_lowercase();
        if query.starts_with("not ")||query.contains("print"){return false}
        let mut rest=query.as_str();let mut count=0;
        while let Some((_,tail))=rest.split_once('('){
            let Some((cond,next))=tail.split_once(')')else{return false};rest=next;count+=1;
            let Some((k,v))=cond.split_once(':')else{return false};
            let Some(n)=px(v.trim())else{return false};
            match k.trim(){"min-width"=>if width<n{return false},"max-width"=>if width>n{return false},"width"=>if (width-n).abs()>0.5{return false},_=>return false}
        }
        count>0||matches!(query.as_str(),"all"|"screen"|"only screen")
    })
}
pub fn parse_for(input:&str,rules:&mut Vec<Rule>,width:f32){
    let mut clean=String::new();let mut rest=input;
    while let Some(i)=rest.find("/*"){clean.push_str(&rest[..i]);rest=&rest[i+2..];if let Some(j)=rest.find("*/"){rest=&rest[j+2..]}else{rest="";break}}
    clean.push_str(rest);
    fn walk(mut s:&str,rules:&mut Vec<Rule>,width:f32,level:usize){
        if level>4{return}
        while let Some(i)=s.find('{'){
            if rules.len()>=1500{break}
            let selector=s[..i].trim();let selector=selector.rsplit(';').next().unwrap_or(selector).trim();
            let mut depth=1;let mut end=None;let mut quote=None;let mut escaped=false;
            for (j,ch) in s.char_indices().filter(|(j,_)|*j>i){
                if escaped{escaped=false;continue}if ch=='\\'{escaped=true;continue}
                if let Some(q)=quote{if q==ch{quote=None}continue}if ch=='"'||ch=='\''{quote=Some(ch);continue}
                match ch{'{'=>depth+=1,'}'=>{depth-=1;if depth==0{end=Some(j);break}},_=>{}}
            }
            let Some(j)=end else{break};let body=&s[i+1..j];s=&s[j+1..];
            if let Some(media)=selector.strip_prefix("@media"){if media_ok(media,width){walk(body,rules,width,level+1)}continue}
            if selector.starts_with('@')||body.contains('{'){continue}
            for sel in selector.split(',').map(str::trim).filter(|s|valid(s)).take(20){
                let specificity=sel.matches('#').count() as u32*10000+(sel.matches('.').count()+sel.matches('[').count()+sel.matches(':').count()) as u32*100+sel.split_whitespace().filter(|s|s.starts_with(|c:char|c.is_ascii_alphabetic())).count() as u32;
                rules.push(Rule{selector:CompiledSelector::parse(sel),body:body.into(),specificity});if rules.len()>=1500{break}
            }
        }
    }walk(&clean,rules,width,0)
}
fn attr_match(n:&Node,s:&str)->bool{
    for op in ["~=","|=","^=","$=","*=","="]{
        if let Some((k,v))=s.split_once(op){
            let Some(actual)=n.attr(k.trim())else{return false};let v=v.trim().trim_matches(['\'','"']);
            return match op{"="=>actual==v,"~="=>actual.split_whitespace().any(|x|x==v),"|="=>actual==v||actual.strip_prefix(v).is_some_and(|x|x.starts_with('-')),"^="=>!v.is_empty()&&actual.starts_with(v),"$="=>!v.is_empty()&&actual.ends_with(v),"*="=>!v.is_empty()&&actual.contains(v),_=>false}
        }
    }n.attr(s.trim()).is_some()
}
fn siblings(d:&Dom,i:usize)->Vec<usize>{
    d.nodes[i].parent.map(|p|d.nodes[p].children.iter().copied().filter(|&j|!d.tag(j).is_empty()).collect()).unwrap_or_default()
}
fn compound(d:&Dom,i:usize,mut s:&str,depth:usize)->bool{
    if depth>4||d.tag(i).is_empty()||s.is_empty(){return false}
    let n=&d.nodes[i];let k=s.find(['.','#','[',':']).unwrap_or(s.len());let tag=&s[..k];
    if !tag.is_empty()&&tag!="*"&&!d.tag(i).eq_ignore_ascii_case(tag){return false}s=&s[k..];
    while !s.is_empty(){
        let marker=s.as_bytes()[0];if !matches!(marker,b'.'|b'#'|b'['|b':'){return false}s=&s[1..];
        if marker==b'['{let Some(k)=s.find(']')else{return false};if !attr_match(n,&s[..k]){return false}s=&s[k+1..];continue}
        let k=s.find(['.','#','[',':','(']).unwrap_or(s.len());let key=&s[..k];s=&s[k..];if key.is_empty(){return false}
        match marker{
            b'#'=>if n.attr("id")!=Some(key){return false},
            b'.'=>if !n.attr("class").is_some_and(|c|c.split_whitespace().any(|x|x==key)){return false},
            b':'=>{
                let arg=if s.starts_with('('){let Some(k)=s.find(')')else{return false};let a=&s[1..k];s=&s[k+1..];Some(a.trim())}else{None};
                let yes=match key{
                    "root"=>n.parent==Some(0)&&d.tag(i)=="html",
                    "first-child"=>siblings(d,i).first()==Some(&i),
                    "last-child"=>siblings(d,i).last()==Some(&i),
                    "only-child"=>siblings(d,i).len()==1,
                    "nth-child"=>{let sib=siblings(d,i);let pos=sib.iter().position(|&j|j==i).map(|j|j+1);match arg{Some("odd")=>pos.is_some_and(|n|n%2==1),Some("even")=>pos.is_some_and(|n|n%2==0),Some(a)=>a.parse::<usize>().ok().is_some_and(|n|Some(n)==pos),_=>false}},
                    "not"=>arg.is_some_and(|a|!a.is_empty()&&!a.contains(char::is_whitespace)&&!compound(d,i,a,depth+1)),
                    "checked"=>n.attr("checked").is_some()||n.attr("selected").is_some(),
                    "disabled"=>n.attr("disabled").is_some(),
                    "enabled"=>matches!(d.tag(i),"input"|"button"|"select"|"textarea")&&n.attr("disabled").is_none(),
                    "link"|"any-link"=>d.tag(i)=="a"&&n.attr("href").is_some(),
                    _=>false
                };if !yes{return false}
            },_=>return false
        }
    }true
}
impl CompiledSelector{
    fn parse(s:&str)->Option<Self>{
    if !valid(s){return None}
    // Tokenize combinators only outside quoted attribute and pseudo arguments.
    let mut parts=Vec::<&str>::new();let mut comb=Vec::<char>::new();let mut start=0;let mut nesting=0i32;let mut quote=None;let mut pending=' ';
    for (k,ch) in s.char_indices(){
        if let Some(q)=quote{if ch==q{quote=None}continue}
        if ch=='\''||ch=='"'{quote=Some(ch);continue}
        if ch=='['||ch=='(' {nesting+=1}if ch==']'||ch==')'{nesting-=1}
        if nesting==0&&(ch.is_whitespace()||matches!(ch,'>'|'+'|'~')){
            let t=s[start..k].trim();if !t.is_empty(){if !parts.is_empty(){comb.push(pending);}parts.push(t);pending=' ';}
            if !ch.is_whitespace(){pending=ch;}start=k+ch.len_utf8();
        }
    }
    let t=s[start..].trim();if !t.is_empty(){if !parts.is_empty(){comb.push(pending)}parts.push(t)}
    if parts.is_empty()||parts.len()>12||nesting!=0||quote.is_some(){return None}
    Some(Self{parts:parts.into_iter().map(str::to_owned).collect(),comb})
    }
    fn matches(&self,d:&Dom,i:usize)->bool{
    fn match_at(d:&Dom,i:usize,parts:&[String],comb:&[char],k:usize,budget:&mut usize)->bool{
        if *budget==0{return false}*budget-=1;
        if !compound(d,i,&parts[k],0){return false}if k==0{return true}
        match comb[k-1]{
            '>'=>d.nodes[i].parent.is_some_and(|p|match_at(d,p,parts,comb,k-1,budget)),
            '+'|'~'=>{let sib=siblings(d,i);let Some(pos)=sib.iter().position(|&j|j==i)else{return false};if comb[k-1]=='+'{pos>0&&match_at(d,sib[pos-1],parts,comb,k-1,budget)}else{sib[..pos].iter().rev().any(|&j|match_at(d,j,parts,comb,k-1,budget))}},
            _=>{let mut p=d.nodes[i].parent;while let Some(j)=p{if match_at(d,j,parts,comb,k-1,budget){return true}if *budget==0{break}p=d.nodes[j].parent}false}
        }
    }match_at(d,i,&self.parts,&self.comb,self.parts.len()-1,&mut 128)
    }
}
pub fn selector_matches(d:&Dom,i:usize,s:&str)->bool{CompiledSelector::parse(s).is_some_and(|selector|selector.matches(d,i))}
pub fn sort_rules(rules:&mut [Rule]){rules.sort_by_key(|r|r.specificity);}
pub fn apply(d:&Dom,i:usize,rules:&[Rule],st:&mut Style){
    let applicable:Vec<_>=rules.iter().filter(|r|r.selector.as_ref().is_some_and(|selector|selector.matches(d,i))).collect();
    // Collect the winning custom properties before resolving any var() uses.
    let inline=d.nodes[i].attr("style");
    for important in [false,true]{
        for body in applicable.iter().map(|r|r.body.as_str()).chain(inline){
            for part in body.split(';').filter(|p|p.trim_end().ends_with("!important")==important){
                if let Some((k,v))=part.split_once(':'){
                    let k=k.trim();let v=v.trim().trim_end_matches("!important").trim();
                    if k.starts_with("--")&&k.len()<=128&&v.len()<=1024&&(st.variables.len()<64||st.variables.contains_key(k)){Arc::make_mut(&mut st.variables).insert(k.into(),v.into());}
                }
            }
        }
    }
    for r in &applicable{for part in r.body.split(';').filter(|p|!p.trim_end().ends_with("!important")){declarations(part,st);}}
    if let Some(inline)=d.nodes[i].attr("style"){for part in inline.split(';').filter(|p|!p.trim_end().ends_with("!important")){declarations(part,st);}}
    for r in &applicable{for part in r.body.split(';').filter(|p|p.trim_end().ends_with("!important")){declarations(part,st);}}
    if let Some(inline)=d.nodes[i].attr("style"){for part in inline.split(';').filter(|p|p.trim_end().ends_with("!important")){declarations(part,st);}}
}

#[cfg(test)]
mod prepared_selector_tests{
    use super::*;
    #[test] fn combinators_attributes_and_cascade(){
        let d=Dom::parse("<section><p id='x' class='a' data-key='a > b'>one</p><p class='b'>two</p><p class='b'>three</p></section>");
        let ids:Vec<_>=d.document_order().into_iter().filter(|&i|d.tag(i)=="p").collect();
        let selectors=[("section > p[data-key='a > b']",vec![true,false,false]),("#x + .b",vec![false,true,false]),("#x ~ .b",vec![false,true,true]),("section p:nth-child(odd)",vec![true,false,true]),("p:not(.a)",vec![false,true,true])];
        for (s,expected) in selectors{
            let prepared=CompiledSelector::parse(s).unwrap();
            assert_eq!(ids.iter().map(|&i|prepared.matches(&d,i)).collect::<Vec<_>>(),expected);
        }
        let mut rules=vec![];parse_for("#x{color:red}p{color:green}.a{color:blue}p{color:black}p{font-size:20px!important}",&mut rules,400.);
        sort_rules(&mut rules);
        let mut a=Style::default();apply(&d,ids[0],&rules,&mut a);assert_eq!(a.color,Some([255,0,0]));assert_eq!(a.size,20.);
        let mut b=Style::default();apply(&d,ids[1],&rules,&mut b);assert_eq!(b.color,Some([0,0,0]));
    }
}
