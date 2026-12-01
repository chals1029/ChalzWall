import { MotionConfig } from 'motion/react';
import { Navbar } from './components/Navbar';
import { HeroWallpaperStage } from './components/HeroWallpaperStage';
import { SpeedCompare } from './components/SpeedCompare';
import { HowItWorksFlow } from './components/HowItWorksFlow';
import { EngineFeatures } from './components/EngineFeatures';
import { FooterCta } from './components/FooterCta';

export function App() {
  return (
    <MotionConfig reducedMotion="user">
      <div className="min-h-screen overflow-x-clip bg-[#08090B] text-[#F4F6FB]">
        <Navbar />
        <main>
          <HeroWallpaperStage />
          <SpeedCompare />
          <HowItWorksFlow />
          <EngineFeatures />
        </main>
        <FooterCta />
      </div>
    </MotionConfig>
  );
}

export default App;
