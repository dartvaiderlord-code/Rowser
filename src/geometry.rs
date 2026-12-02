//! Bounded layout geometry, independent of the UI renderer.
#[derive(Debug,Clone,Copy,PartialEq)]
pub enum Track{Px(f32),Percent(f32),Fr(f32)}
pub fn tracks(s:&str)->Option<Vec<Track>>{
    fn one(s:&str)->Option<Track>{
        if s=="auto"{return Some(Track::Fr(1.))}
        for (suffix,kind) in [("px",0),("%",1),("fr",2)]{
            if let Some(v)=s.strip_suffix(suffix){
                let n=v.parse::<f32>().ok()?;if !n.is_finite()||n<0.{return None}
                return Some(match kind{0=>Track::Px(n.min(2000.)),1=>Track::Percent(n.min(100.)),_=>Track::Fr(n.min(100.))})
            }
        }
        if s=="0"{Some(Track::Px(0.))}else{None}
    }
    let mut out=vec![];
    if let Some(inner)=s.trim().strip_prefix("repeat(").and_then(|v|v.strip_suffix(')')){
        let (n,body)=inner.split_once(',')?;let n=n.trim().parse::<usize>().ok()?;
        if n==0||n>6{return None}
        let row=body.split_whitespace().map(one).collect::<Option<Vec<_>>>()?;
        if row.is_empty()||row.len()*n>6{return None}
        for _ in 0..n{out.extend_from_slice(&row);}
    }else{for token in s.split_whitespace(){if out.len()>=6{return None}out.push(one(token)?);}}
    if out.is_empty(){None}else{Some(out)}
}
// Fit tracks to a narrow viewport instead of introducing horizontal overflow.
pub fn widths(tracks:&[Track],available:f32,gap:f32,zoom:f32)->Vec<f32>{
    let available=available.max(0.);let room=(available-gap.max(0.)*tracks.len().saturating_sub(1) as f32).max(0.);
    let fixed=|t:&Track|match t{Track::Px(v)=>v*zoom,Track::Percent(v)=>available*v/100.,Track::Fr(_)=>0.};
    let total: f32=tracks.iter().map(fixed).sum();
    let fr: f32=tracks.iter().map(|t|if let Track::Fr(v)=t{*v}else{0.}).sum();
    let scale=if total>room&&total>0.{room/total}else{1.};
    let spare=(room-total).max(0.);
    tracks.iter().map(|t|match t{Track::Fr(v) if fr>0.=>spare*v/fr,Track::Fr(_)=>0.,_=>fixed(t)*scale}).collect()
}
#[derive(Debug,Clone,Copy)]
pub struct BoxGeometry{pub width:f32,pub inner:f32,pub offset:f32}
pub fn box_geometry(available:f32,zoom:f32,style:&super::Style)->BoxGeometry{
    let full=available.max(1.);
    let left=style.margin_left*zoom;let right=style.margin_right*zoom;
    let space=(full-left-right).max(1.);
    let edges=style.padding_edges.unwrap_or([style.padding;4]);
    let padding=edges[1]*zoom+edges[3]*zoom+2.*style.border_width*zoom;
    let addition=if style.border_box{0.}else{padding};
    let specified=style.width.map(|v|v*zoom).or_else(||style.width_percent.map(|v|space*v/100.));
    let maximum=style.max_width.map(|v|v*zoom).or_else(||style.max_width_percent.map(|v|space*v/100.)).map(|v|v+addition).unwrap_or(space);
    let minimum=style.min_width.map(|v|v*zoom+addition).unwrap_or(0.);
    let width=specified.map(|v|v+addition).unwrap_or(space).min(maximum).max(minimum).clamp(1.,space);
    let free=(space-width).max(0.);
    let offset=left+match (style.margin_auto_left,style.margin_auto_right){(true,true)=>free/2.,(true,false)=>free,_=>0.};
    BoxGeometry{width,inner:(width-padding).max(1.),offset}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn mixed_grid(){
        let t=tracks("80px 1fr 2fr").unwrap();assert_eq!(widths(&t,320.,10.,1.),vec![80.,220./3.,440./3.]);
        let t=tracks("repeat(2, 25% 1fr)").unwrap();assert_eq!(widths(&t,400.,0.,1.),vec![100.;4]);
        let t=tracks("200px 200px").unwrap();assert_eq!(widths(&t,210.,10.,1.),vec![100.,100.]);
        assert!(tracks("repeat(7, 1fr)").is_none());assert!(tracks("minmax(0, 1fr)").is_none());
    }
    #[test] fn box_model(){
        let mut s=super::super::Style::default();s.width=Some(100.);s.padding_edges=Some([3.,10.,5.,20.]);s.border_width=2.;s.margin_auto_left=true;s.margin_auto_right=true;
        let g=box_geometry(300.,1.,&s);assert_eq!(g.width,134.);assert_eq!(g.inner,100.);assert_eq!(g.offset,83.);
        s.border_box=true;let g=box_geometry(300.,1.,&s);assert_eq!(g.width,100.);assert_eq!(g.inner,66.);assert_eq!(g.offset,100.);
        s.max_width_percent=Some(20.);assert_eq!(box_geometry(300.,1.,&s).width,60.);
    }
}
