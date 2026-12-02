//! Native HTML disclosure and numeric indicators.
use super::Dom;
pub fn summary_node(d:&Dom,i:usize)->Option<usize>{
    if d.tag(i)!="details"{return None}
    d.nodes[i].children.iter().copied().find(|&c|d.tag(c)=="summary")
}
pub fn details_label(d:&Dom,i:usize)->String{
    summary_node(d,i).map(|c|d.text_content(c)).filter(|s|!s.trim().is_empty())
        .map(|s|s.chars().take(512).collect()).unwrap_or_else(||"Details".into())
}
pub fn toggle_details(d:&mut Dom,i:usize)->bool{
    if d.nodes.get(i).is_none()||d.tag(i)!="details"||!d.connected(i){return false}
    if d.nodes[i].attr("open").is_some(){d.remove_attr(i,"open");}else{d.set_attr(i,"open","");}
    true
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Indicator{Determinate(f32),Indeterminate}
pub fn indicator(d:&Dom,i:usize)->Option<Indicator>{
    let n=d.nodes.get(i)?;
    let number=|key:&str|n.attr(key).and_then(|s|s.trim().parse::<f64>().ok()).filter(|v|v.is_finite());
    match d.tag(i){
        "progress"=>{
            let max=number("max").filter(|v|*v>0.).unwrap_or(1.);
            let Some(value)=number("value")else{return Some(Indicator::Indeterminate)};
            Some(Indicator::Determinate((value.clamp(0.,max)/max) as f32))
        },
        "meter"=>{
            let min=number("min").unwrap_or(0.);
            let max=number("max").unwrap_or(1.).max(min);
            let value=number("value").unwrap_or(0.).clamp(min,max);
            let scale=min.abs().max(max.abs()).max(1.);
            let span=max/scale-min/scale;
            Some(Indicator::Determinate(if span>0.{((value/scale-min/scale)/span).clamp(0.,1.) as f32}else{0.}))
        },
        _=>None
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn disclosure_and_indicators(){
        let mut d=Dom::parse("<details><summary>More</summary><p>secret</p><details open><summary>Inner</summary><p>nested</p></details></details><progress value='3' max='4'></progress><progress></progress><meter min='-10' max='10' value='5'></meter><meter min='-1e308' max='1e308' value='0'></meter>");
        let ids=d.document_order();let detail=*ids.iter().find(|&&i|d.tag(i)=="details").unwrap();
        assert_eq!(details_label(&d,detail),"More");
        let texts=|d:&Dom|super::super::layout(d,&[]).into_iter().map(|b|b.text).collect::<Vec<_>>();
        assert!(!texts(&d).iter().any(|s|s=="secret"||s=="nested"));
        assert!(toggle_details(&mut d,detail));assert!(texts(&d).iter().any(|s|s=="secret"));assert!(texts(&d).iter().any(|s|s=="nested"));
        assert!(toggle_details(&mut d,detail));assert!(!texts(&d).iter().any(|s|s=="nested"));
        let indicators:Vec<_>=ids.iter().filter_map(|&i|indicator(&d,i)).collect();
        assert_eq!(indicators,vec![Indicator::Determinate(0.75),Indicator::Indeterminate,Indicator::Determinate(0.75),Indicator::Determinate(0.5)]);
    }
}
