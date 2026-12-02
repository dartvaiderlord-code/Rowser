//! Cached row boundaries for the immediate-mode renderer. No per-frame row allocations.
use super::Block;
use std::ops::Range;
#[derive(Default,Debug)]
pub struct RenderPlan{
    pub rows:Vec<Range<usize>>,
    pub has_content:bool
}
impl RenderPlan{
    pub fn new(blocks:&[Block])->Self{
        let mut rows:Vec<Range<usize>>=Vec::new();
        let mut has_content=false;
        for (i,b) in blocks.iter().enumerate(){
            has_content|=!b.text.trim().is_empty()||b.control.is_some()||b.image.is_some();
            let starts=b.new_line||rows.last().is_none_or(|r|blocks[r.start].boxes.iter().map(|s|s.id).ne(b.boxes.iter().map(|s|s.id)));
            if starts{rows.push(i..i+1);}else if let Some(row)=rows.last_mut(){row.end=i+1;}
        }
        Self{rows,has_content}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn rows_equivalent_to_previous_grouping(){
        let dom=super::super::Dom::parse("<p>A <b>B</b><br>C</p><div style='padding:5px;background:red'><span>D</span><span>E</span><div style='border:1px solid blue'>F</div>G</div><p>H</p><div style='display:grid;grid-template-columns:1fr 2fr'><span>I</span><span>J</span><span>K</span></div>");
        let blocks=super::super::layout(&dom,&[]);
        let mut old:Vec<Vec<usize>>=vec![];
        for (i,b) in blocks.iter().enumerate(){
            if b.new_line||old.last().and_then(|r|r.first()).is_none_or(|&j|blocks[j].boxes.iter().map(|x|x.id).ne(b.boxes.iter().map(|x|x.id))){old.push(vec![])}
            old.last_mut().unwrap().push(i);
        }
        let plan=RenderPlan::new(&blocks);
        let actual:Vec<Vec<usize>>=plan.rows.iter().map(|r|r.clone().collect()).collect();
        assert_eq!(old,actual);assert!(plan.has_content);
        assert_eq!(plan.rows.iter().flat_map(|r|r.clone()).collect::<Vec<_>>(),(0..blocks.len()).collect::<Vec<_>>());
        assert!(RenderPlan::new(&[]).rows.is_empty());assert!(!RenderPlan::new(&[]).has_content);
    }
    #[test] fn many_rows_and_box_transitions(){
        let html="<p>row <b>bold</b></p>".repeat(1200);
        let blocks=super::super::layout(&super::super::Dom::parse(&html),&[]);
        let plan=RenderPlan::new(&blocks);assert_eq!(plan.rows.len(),1200);
        assert_eq!(plan.rows.last().unwrap().end,blocks.len());
        assert!(plan.rows.iter().all(|r|r.len()==2));
    }
}
