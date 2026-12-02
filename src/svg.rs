//! Small native SVG rasterizer. Deliberately excludes path, transforms, text and external references.
use super::Dom;
pub struct Raster{pub width:usize,pub height:usize,pub rgba:Vec<u8>}
fn number(s:&str)->Option<f32>{let v=s.trim().trim_end_matches("px").parse::<f32>().ok()?;if v.is_finite()&&v.abs()<=1_000_000.{Some(v)}else{None}}
fn attr(d:&Dom,i:usize,k:&str,default:f32)->f32{d.nodes[i].attr(k).and_then(number).unwrap_or(default)}
fn color(v:&str)->Option<[u8;3]>{
    let s=v.trim().to_ascii_lowercase();
    if let Some(h)=s.strip_prefix('#'){if !h.is_ascii(){return None}return match h.len(){3=>Some([u8::from_str_radix(&h[0..1],16).ok()?*17,u8::from_str_radix(&h[1..2],16).ok()?*17,u8::from_str_radix(&h[2..3],16).ok()?*17]),6=>Some([u8::from_str_radix(&h[0..2],16).ok()?,u8::from_str_radix(&h[2..4],16).ok()?,u8::from_str_radix(&h[4..6],16).ok()?]),_=>None}}
    Some(match s.as_str(){"black"=>[0,0,0],"white"=>[255,255,255],"red"=>[255,0,0],"blue"=>[0,0,255],"green"=>[0,128,0],"yellow"=>[255,255,0],"orange"=>[255,165,0],"gray"|"grey"=>[128,128,128],"purple"=>[128,0,128],_=>return None})
}
fn blend(p:&mut [u8],c:[u8;3],a:f32){
    let old=p[3] as f32/255.;let alpha=a+old*(1.-a);if alpha<=0.{return}
    for k in 0..3{p[k]=((c[k] as f32*a+p[k] as f32*old*(1.-a))/alpha).round().clamp(0.,255.) as u8;}
    p[3]=(alpha*255.).round().clamp(0.,255.) as u8;
}
fn segment(x:f32,y:f32,a:(f32,f32),b:(f32,f32))->f32{
    let dx=b.0-a.0;let dy=b.1-a.1;let len=dx*dx+dy*dy;
    let t=if len>0.{((x-a.0)*dx+(y-a.1)*dy)/len}else{0.}.clamp(0.,1.);
    ((x-a.0-dx*t).powi(2)+(y-a.1-dy*t).powi(2)).sqrt()
}
pub fn render(d:&Dom,root:usize)->Option<Raster>{
    if d.tag(root)!="svg"{return None}
    let vb:Vec<f32>=d.nodes[root].attr("viewbox").unwrap_or("").split(|c:char|c.is_whitespace()||c==',').filter(|s|!s.is_empty()).filter_map(number).take(5).collect();
    let (vx,vy,vw,vh)=if vb.len()==4&&vb[2]>0.&&vb[3]>0.{(vb[0],vb[1],vb[2],vb[3])}else{(0.,0.,attr(d,root,"width",300.),attr(d,root,"height",150.))};
    if vw<=0.||vh<=0.{return None}
    let w=attr(d,root,"width",vw).clamp(1.,256.).round() as usize;
    let h=attr(d,root,"height",vh).clamp(1.,256.).round() as usize;
    let scale=(w as f32/vw).min(h as f32/vh);
    let dx=(w as f32-vw*scale)/2.;let dy=(h as f32-vh*scale)/2.;
    let mut rgba=vec![0;w*h*4];
    let mut stack=vec![(root,Some([0,0,0]),None,1f32,1f32)];
    let mut shapes=0;let mut visited=0;
    while let Some((i,inherited,old_stroke,old_sw,old_alpha))=stack.pop(){
        visited+=1;if visited>256||shapes>=16{break}
        let n=&d.nodes[i];let fill=n.attr("fill").map(color).unwrap_or(inherited);
        let stroke=n.attr("stroke").map(color).unwrap_or(old_stroke);
        let sw=attr(d,i,"stroke-width",old_sw).clamp(0.,1000.);
        let alpha=old_alpha*attr(d,i,"opacity",1.).clamp(0.,1.);
        let tag=d.tag(i);
        if matches!(tag,"svg"|"g"){for &c in n.children.iter().rev(){stack.push((c,fill,stroke,sw,alpha));}continue}
        if !matches!(tag,"rect"|"circle"|"ellipse"|"line"|"polygon"|"polyline"){continue}
        shapes+=1;
        let x=attr(d,i,"x",0.);let y=attr(d,i,"y",0.);let rw=attr(d,i,"width",0.);let rh=attr(d,i,"height",0.);
        let cx=attr(d,i,"cx",0.);let cy=attr(d,i,"cy",0.);let r=attr(d,i,"r",0.);
        let rx=if tag=="circle"{r}else{attr(d,i,"rx",0.)};let ry=if tag=="circle"{r}else{attr(d,i,"ry",0.)};
        let a=(attr(d,i,"x1",0.),attr(d,i,"y1",0.));let b=(attr(d,i,"x2",0.),attr(d,i,"y2",0.));
        let nums:Vec<f32>=n.attr("points").unwrap_or("").split(|c:char|c.is_whitespace()||c==',').filter(|s|!s.is_empty()).filter_map(number).take(64).collect();
        let points:Vec<(f32,f32)>=nums.chunks_exact(2).map(|p|(p[0],p[1])).collect();
        // Keep polygon work bounded to 32 vertices and at most 16 shapes.
        for py in 0..h{for px in 0..w{
            let u=(px as f32+0.5-dx)/scale+vx;let v=(py as f32+0.5-dy)/scale+vy;
            if u<vx||u>vx+vw||v<vy||v>vy+vh{continue}
            let (inside,edge)=match tag{
                "rect" if rw>0.&&rh>0.=>{let inside=u>=x&&u<=x+rw&&v>=y&&v<=y+rh;let dist=segment(u,v,(x,y),(x+rw,y)).min(segment(u,v,(x+rw,y),(x+rw,y+rh))).min(segment(u,v,(x+rw,y+rh),(x,y+rh))).min(segment(u,v,(x,y+rh),(x,y)));(inside,dist<=sw/2.)},
                "circle"|"ellipse" if rx>0.&&ry>0.=>{let q=(((u-cx)/rx).powi(2)+((v-cy)/ry).powi(2)).sqrt();(q<=1.,(q-1.).abs()*rx.min(ry)<=sw/2.)},
                "line"=>(false,segment(u,v,a,b)<=sw/2.),
                "polygon"|"polyline" if points.len()>=2=>{let mut inside=false;let mut edge=false;
                    let count=if tag=="polygon"{points.len()}else{points.len()-1};
                    for j in 0..count{let a=points[j];let b=points[(j+1)%points.len()];if (a.1>v)!=(b.1>v)&&u<(b.0-a.0)*(v-a.1)/(b.1-a.1)+a.0{inside=!inside;}if stroke.is_some()&&segment(u,v,a,b)<=sw/2.{edge=true;}}
                    (tag=="polygon"&&inside,edge)
                },_=> (false,false)
            };
            let p=&mut rgba[(py*w+px)*4..(py*w+px)*4+4];
            if inside{if let Some(c)=fill{blend(p,c,alpha);}}
            if edge&&sw>0.{if let Some(c)=stroke{blend(p,c,alpha);}}
        }}
    }
    if shapes==0{return None}
    Some(Raster{width:w,height:h,rgba})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn rectangle(){
        let d=Dom::parse("<svg width='10' height='10' viewBox='0 0 10 10'><rect x='2' y='2' width='6' height='6' fill='#f00'/></svg>");
        let r=render(&d,1).unwrap();assert_eq!((r.width,r.height),(10,10));assert_eq!(&r.rgba[0..4],&[0,0,0,0]);assert_eq!(&r.rgba[220..224],&[255,0,0,255]);
    }
}
