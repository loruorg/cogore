from pathlib import Path
import argparse,re,hashlib,subprocess
parser=argparse.ArgumentParser(description="Keep private Path header fields equal to shared contracts.")
parser.add_argument("--check", action="store_true")
parser.add_argument("--source-root", type=Path, default=Path(__file__).resolve().parent.parent)
parser.add_argument("--output-root", type=Path, default=Path(__file__).resolve().parent.parent)
args=parser.parse_args()
ROOT=args.source_root.resolve()
STAGE=args.output_root.resolve()
source=(ROOT/'crates/content/src/spec.rs').read_text()
# The Path module reads only Path levels. Challenge, concept and comparison
# records stay raw in the pack loader; fluid traffic classes stay JSON values
# and tune controls stay raw, so new fluid fields do not grow the 2 MiB Path
# module. The canonical identity sorts keys, so the hash bytes stay the same.
models=[('SimInput','LevelInput'),('LevelSpec','Header')]
renames=dict(models)
def body(name):
 source=(ROOT/'crates/sim/src/lib.rs').read_text() if name=='SimInput' else (ROOT/'crates/content/src/spec.rs').read_text()
 start=source.index('pub struct '+name+' {')+len('pub struct '+name+' {')
 end=source.index('\n}',start)
 return source[start:end]
def without_schema(text):
 lines=text.splitlines(keepends=True);out=[];skip=False;depth=0
 for line in lines:
  if not skip and line.strip().startswith(('#[schemars(', '#[ts(')):
   skip=True;depth=0
  if skip:
   depth+=line.count('[')-line.count(']')
   if depth==0:skip=False
  elif not line.strip().startswith('///'):out.append(line)
 return ''.join(out)
output='''//! Generated from shared content header fields. Run python3 tools/path-header-fields.py --check before use.
//! Other lab bodies remain raw; the deployment pack validator owns their model rules.
use cogore_content::*;
use cogore_content::path::PathError;
use serde::{Deserialize, Deserializer, de};
use serde_json::value::RawValue;
use std::collections::BTreeMap;
/// Fluid traffic in a Path header. A valid Path level has no class; test
/// packs can carry classes. Each class stays one JSON value, so its canonical
/// identity bytes equal the shared typed record (sorted keys, same values)
/// without the large fluid traffic decoder in the 2 MiB Path module.
#[derive(Clone, Debug, Default, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PathTraffic {
    pub classes: Vec<serde_json::Value>,
    pub primary_class: String,
}
/// A non-Path level in the same pack: only its ID and lab kind are read.
#[derive(Deserialize)]
pub(super) struct OtherLevel {
    pub id: String,
    #[serde(default, deserialize_with = "raw_lab", rename = "lab")]
    _lab: Option<Box<RawValue>>,
}
fn raw_lab<'de,D:Deserializer<'de>>(decoder:D)->Result<Option<Box<RawValue>>,D::Error>{
    let lab=Option::<Box<RawValue>>::deserialize(decoder)?;
    if let Some(raw)=&lab {
        #[derive(Deserialize)]
        struct Kind{kind:String}
        let probe:Kind=serde_json::from_str(raw.get()).map_err(de::Error::custom)?;
        if !matches!(probe.kind.as_str(),"path"|"workQueue"|"tx"|"raft"|"clock") {
            return Err(de::Error::custom("The unrelated lab kind is unknown."));
        }
    }
    Ok(lab)
}
'''
for native,name in models:
 source=(ROOT/'crates/sim/src/lib.rs').read_text() if native=='SimInput' else (ROOT/'crates/content/src/spec.rs').read_text()
 text=without_schema(body(native)).replace('crate::','cogore_content::')
 if native=='LevelSpec':
  assert 'pub lab: Option<LabSpec>,' in text
  text=text.replace('    #[serde(default)]\n    pub lab: Option<LabSpec>,','    #[serde(default, deserialize_with = "raw_lab")]\n    pub lab: Option<Box<RawValue>>,')
  assert text.count('    pub traffic: Traffic,')==1
  text=text.replace('    pub traffic: Traffic,','    pub traffic: PathTraffic,')
  assert text.count('    pub tune_controls: Option<cogore_content::TuneControls>,')==1
  text=text.replace('    pub tune_controls: Option<cogore_content::TuneControls>,','    pub tune_controls: Option<Box<RawValue>>,')
 if native=='SimInput':
  text=text.replace('Option<LabSpec>', 'Option<()>').replace('pub options: SimOptions,','pub options: crate::SimOptions,').replace('with = "seed_string"','with = "cogore_content::seed"')
 for old,new in renames.items():text=re.sub(r'\b'+old+r'\b',new,text)
 start=source.index('pub struct '+native+' {'); prefix=source[source.rfind('#[derive',0,start):start]
 attrs='\n'.join(line for line in prefix.splitlines() if not line.startswith('#[derive'))
 derives='Clone, Debug, serde::Serialize, Deserialize' if native in ['SimInput','LevelSpec'] else 'serde::Serialize, Deserialize'
 output+='#[derive('+derives+')]\n'+attrs+'\npub(super) struct '+name+' {'+text+'\n}\n'
fields=re.findall(r'^    pub (\w+):',body('LevelSpec'),re.MULTILINE);assert fields.count('lab')==1
output+='''fn parse(bytes:&[u8])->Result<Header,PathError>{
    serde_json::from_slice(bytes).map_err(|error|PathError::at("level",error.to_string()))
}
pub(super) fn path_level(bytes:&[u8])->Result<Header,PathError>{
    let header=parse(bytes)?;
    if header.lab.is_some(){return Err(PathError::at("level.lab","Only the checked removed Path lab is permitted."));}
    Ok(header)
}
pub(super) fn other_level(bytes:&[u8])->Result<OtherLevel,PathError>{
    serde_json::from_slice(bytes).map_err(|error|PathError::at("level",error.to_string()))
}
'''
output=subprocess.run(['rustfmt','--edition','2024','--config','skip_children=true'],input=output,text=True,capture_output=True,check=True).stdout
path=STAGE/'crates/sim/src/labs/path/header.rs'
if args.check:
 assert path.read_text()==output,'Shared fields or generated header changed.'
 print('All generated header fields match current LevelSpec and nested pack headers.')
else:
 path.parent.mkdir(parents=True,exist_ok=True);path.write_text(output)
 print(hashlib.sha256(path.read_bytes()).hexdigest())
