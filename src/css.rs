//! Small, intentionally incomplete CSS engine (no JS or external browser engine).
use super::{Node,Dom};
#[derive(Debug,Clone,PartialEq)]
pub struct Style{
    pub size:f32,pub bold:bool,pub italic:bool,pub color:Option<[u8;3]>,pub background:Option<[u8;3]>,
    pub display:Option<String>,pub hidden:bool,pub width:Option<f32>,pub height:Option<f32>,pub align:Option<String>,pub margin_top:f32,pub margin_bottom:f32,pub padding:f32,pub flex_row:bool,pub grid_cols:usize,pub no_marker:bool,pub border_width:f32,pub border_color:Option<[u8;3]>,pub radius:f32,pub max_width:Option<f32>,pub width_percent:Option<f32>,pub margin_left:f32,pub margin_right:f32,pub gap:f32
}
impl Default for Style{fn default()->Self{Self{size:16.,bold:false,italic:false,color:None,background:None,display:None,hidden:false,width:None,height:None,align:None,margin_top:0.,margin_bottom:0.,padding:0.,flex_row:false,grid_cols:0,no_marker:false,border_width:0.,border_color:None,radius:0.,max_width:None,width_percent:None,margin_left:0.,margin_right:0.,gap:0.}}}
pub struct Rule{selector:String,body:String,specificity:u32}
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
pub fn declarations(body:&str,st:&mut Style){
    for part in body.split(';'){
        let Some((k,v))=part.split_once(':') else{continue};
        let key=k.trim().to_ascii_lowercase();let val=v.trim().trim_end_matches("!important").trim().to_ascii_lowercase();
        match key.as_str(){
            "color"=>if let Some(c)=color(&val){st.color=Some(c)},
            "background"|"background-color"=>if let Some(c)=color(&val){st.background=Some(c)}else if val=="transparent"{st.background=None},
            "font-size"=>{let n=if let Some(v)=val.strip_suffix("rem"){v.parse::<f32>().ok().map(|v|v*16.)}else if let Some(v)=val.strip_suffix("em"){v.parse::<f32>().ok().map(|v|v*st.size)}else if let Some(v)=val.strip_suffix("%"){v.parse::<f32>().ok().map(|v|v*st.size/100.)}else{px(&val)};if let Some(n)=n.filter(|n|n.is_finite()){st.size=n.clamp(8.,80.)}},
            "font-weight"=>st.bold=val=="bold"||val=="bolder"||val.parse::<u16>().is_ok_and(|n|n>=600),
            "font-style"=>st.italic=val=="italic"||val=="oblique",
            "display"=>st.display=Some(val),
            "visibility"=>st.hidden=val=="hidden"||val=="collapse",
            "width"=>{st.width=px(&val);st.width_percent=val.strip_suffix('%').and_then(|v|v.parse::<f32>().ok()).filter(|v|v.is_finite()).map(|v|v.clamp(1.,100.));},
            "height"=>st.height=px(&val),
            "max-width"=>st.max_width=px(&val),
            "border-radius"=>if let Some(n)=val.split_whitespace().next().and_then(px){st.radius=n.min(40.)},
            "border-width"=>if let Some(n)=val.split_whitespace().next().and_then(px){st.border_width=n.min(8.)},
            "border-color"=>st.border_color=color(&val),
            "border-style"=>if val=="none"||val=="hidden"{st.border_width=0.}else if st.border_width==0.{st.border_width=1.},
            "border"=>{if val=="none"||val=="0"{st.border_width=0.}else{for v in val.split_whitespace(){if let Some(n)=px(v){st.border_width=n.min(8.)}else if let Some(c)=color(v){st.border_color=Some(c)}else if v=="solid"&&st.border_width==0.{st.border_width=1.}}}},
            "gap"|"column-gap"=>if let Some(n)=val.split_whitespace().next().and_then(px){st.gap=n.min(32.)},
            "margin-left"=>if let Some(n)=px(&val){st.margin_left=n.min(60.)},
            "margin-right"=>if let Some(n)=px(&val){st.margin_right=n.min(60.)},
            "text-align"=>if matches!(val.as_str(),"left"|"center"|"right"|"start"|"end"){st.align=Some(val)},
            "padding"=>if let Some(n)=val.split_whitespace().next().and_then(px){st.padding=n.min(40.)},
            "list-style"|"list-style-type"=>st.no_marker=val=="none",
            "flex-direction"=>st.flex_row=matches!(val.as_str(),"row"|"row-reverse"),
            "grid-template-columns"=>{st.grid_cols=if let Some(s)=val.strip_prefix("repeat("){s.split(',').next().and_then(|v|v.trim().parse::<usize>().ok()).unwrap_or(0).min(6)}else{val.split_whitespace().count().min(6)}},
            "margin-top"=>if let Some(n)=px(&val){st.margin_top=n.min(60.)},
            "margin-bottom"=>if let Some(n)=px(&val){st.margin_bottom=n.min(60.)},
            "margin"=>{let v:Vec<_>=val.split_whitespace().collect();if let Some(n)=v.first().and_then(|s|px(s)){st.margin_top=n.min(60.);st.margin_bottom=v.get(2).and_then(|s|px(s)).unwrap_or(n).min(60.);}},
            _=>{}
        }
    }
}
fn valid(s:&str)->bool{
    !s.is_empty() && s.len()<=256 && s.bytes().all(|b|b.is_ascii_alphanumeric()||b.is_ascii_whitespace()||matches!(b,b'-'|b'_'|b'.'|b'#'|b'*'|b'>'))
}
pub fn parse(input:&str,rules:&mut Vec<Rule>){
    let mut clean=String::new();let mut rest=input;
    while let Some(i)=rest.find("/*"){clean.push_str(&rest[..i]);rest=&rest[i+2..];if let Some(j)=rest.find("*/"){rest=&rest[j+2..]}else{rest="";break}}
    clean.push_str(rest);let mut s=clean.as_str();
    while let Some(i)=s.find('{'){
        if rules.len()>=1500{break}
        let selector=s[..i].trim();let mut depth=1;let mut end=None;
        for (j,b) in s.as_bytes().iter().enumerate().skip(i+1){match b{b'{'=>depth+=1,b'}'=>{depth-=1;if depth==0{end=Some(j);break}},_=>{}}}
        let Some(j)=end else{break};let body=&s[i+1..j];s=&s[j+1..];
        if selector.starts_with('@')||body.contains('{'){continue}
        for sel in selector.split(',').map(str::trim).filter(|s|valid(s)).take(20){
            let specificity=sel.matches('#').count() as u32*10000+sel.matches('.').count() as u32*100+sel.split_whitespace().filter(|s|s.starts_with(|c:char|c.is_ascii_alphabetic())).count() as u32;
            rules.push(Rule{selector:sel.into(),body:body.into(),specificity});
            if rules.len()>=1500{break}
        }
    }
}
fn matches(n:&Node,tag:&str,s:&str)->bool{
    let i=s.find(['.','#']).unwrap_or(s.len());let t=&s[..i];
    if !t.is_empty()&&t!="*"&&!tag.eq_ignore_ascii_case(t){return false}
    let mut tail=&s[i..];
    while !tail.is_empty(){
        let marker=tail.as_bytes()[0];tail=&tail[1..];let j=tail.find(['.','#']).unwrap_or(tail.len());let v=&tail[..j];tail=&tail[j..];
        if v.is_empty(){return false}
        if marker==b'#'&&n.attr("id")!=Some(v){return false}
        if marker==b'.'&&!n.attr("class").is_some_and(|c|c.split_whitespace().any(|x|x==v)){return false}
    }true
}
fn selector_matches(d:&Dom,i:usize,s:&str)->bool{
    let normalized=s.replace('>'," > ");
    let mut parts=normalized.split_whitespace().rev();
    let Some(last)=parts.next() else{return false};
    if !matches(&d.nodes[i],d.tag(i),last){return false}
    let mut current=i;
    while let Some(part)=parts.next(){
        if part==">"{
            let Some(sel)=parts.next() else{return false};
            let Some(p)=d.nodes[current].parent else{return false};
            if !matches(&d.nodes[p],d.tag(p),sel){return false}
            current=p;
        }else{
            let mut p=d.nodes[current].parent;let mut found=None;
            while let Some(j)=p{if matches(&d.nodes[j],d.tag(j),part){found=Some(j);break}p=d.nodes[j].parent;}
            let Some(j)=found else{return false};current=j;
        }
    }true
}
pub fn apply(d:&Dom,i:usize,rules:&[Rule],st:&mut Style){
    let mut applicable:Vec<_>=rules.iter().enumerate().filter(|(_,r)|selector_matches(d,i,&r.selector)).collect();
    applicable.sort_by_key(|(i,r)|(r.specificity,*i));
    for (_,r) in applicable{declarations(&r.body,st)}
}
